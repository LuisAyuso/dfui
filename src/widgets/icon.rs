use crate::tokens;
use std::time::Duration;

use taffy::{AvailableSpace, Size, Style};

use super::Styled;
use super::button::{Handler, Tap};
use super::label::Emphasis;
use crate::anim::{Animated, ease};
use crate::path::Shape;
use crate::render::Rect;
use crate::text::Text;
use crate::theme::Ink;
use crate::widget::{BuildCx, Element, Event, EventCx, Focus, PaintCx, Widget};

/// Icon scale while pressed.
const PRESSED: f32 = 0.8;
const PRESS: Duration = tokens::motion::SHORT;
/// Long enough for the overshoot to read as a spring.
const RELEASE: Duration = tokens::motion::LONG;

/// Ease-out that passes the target by 25% of the move halfway through and
/// settles back: from [`PRESSED`], the icon peaks ~5% above its size.
fn spring(t: f32) -> f32 {
    let u = t - 1.0;
    1.0 + 4.0 * u * u * u + 3.0 * u * u
}

#[derive(Default)]
struct IconState {
    tap: Tap,
    scale: Animated<f32>,
    emphasis: Option<Emphasis>,
}

/// A [`Shape`] drawn `size` px square in one color; a button with `on_click`.
pub struct Icon {
    shape: Shape,
    /// What it shows where the interface reads right to left, if that differs.
    flipped: Option<Shape>,
    size: f32,
    color: Ink,
    on_click: Option<Handler>,
    enabled: bool,
    style: Style,
}

/// `shape` as a 24 px icon.
#[doc = example!("icon")]
pub fn icon(shape: &Shape) -> Icon {
    Icon {
        shape: shape.clone(),
        flipped: None,
        size: 24.0,
        color: Ink::Content,
        on_click: None,
        enabled: true,
        style: Style::default(),
    }
}

/// A borderless button showing `shape`: the icon shrinks while pressed and
/// springs back past its size on release. Padded by 10 px to a comfortable
/// touch target; `.padding(4.0)` packs a grid tighter. Without `on_click` it
/// is an inert slot of the same size, to line up with the buttons beside it.
pub fn icon_button(shape: &Shape) -> Icon {
    icon(shape).padding(10.0)
}

impl Icon {
    /// Turns the icon `degrees` clockwise, e.g. an arrow to a wind direction;
    /// see [`Shape::rotated`].
    pub fn rotate(mut self, degrees: f32) -> Self {
        self.shape = self.shape.rotated(degrees);
        self.flipped = self.flipped.map(|_| self.shape.mirrored());
        self
    }

    /// Mirrors the icon where the interface reads right to left, for one that
    /// points along it: an arrow, a chevron, "send". Others stay as they are.
    pub fn directional(mut self) -> Self {
        self.flipped = Some(self.shape.mirrored());
        self
    }

    /// Width and height of the drawn shape, logical px; 24 by default.
    /// Padding, as on [`icon_button`], comes on top.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }
    /// Fill color; by default the content color of the enclosing container or button.
    pub fn color(mut self, c: impl Into<Ink>) -> Self {
        self.color = c.into();
        self
    }
    /// Runs on a release inside the icon, which then animates like [`icon_button`].
    pub fn on_click(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
    /// When false the icon is dimmed and ignores input; it keeps its size.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

impl From<Icon> for Element {
    fn from(w: Icon) -> Self {
        Element::new(w)
    }
}

impl Styled for Icon {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Icon {
    fn focus(&self) -> Option<Focus> {
        let tappable = self.enabled && self.on_click.is_some();
        tappable.then_some(Focus {
            radius: tokens::radius::PILL.into(),
            keyboard: None,
        })
    }
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure(&self, _: Size<Option<f32>>, _: Size<AvailableSpace>, _: &Text) -> Size<f32> {
        Size::length(self.size)
    }
    fn measure_key(&self) -> u64 {
        self.size.to_bits() as u64
    }
    fn expand(&self, cx: &mut BuildCx) {
        cx.state.get::<IconState>().emphasis = cx.scope.get::<Emphasis>().cloned();
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        let s = cx.state.get::<IconState>();
        if s.tap.pressed && self.enabled {
            s.scale.to(PRESSED, now, PRESS, ease::out_cubic);
        } else {
            s.scale.to(1.0, now, RELEASE, spring);
        }
        let k = s.scale.get(now);
        if s.scale.running(now) {
            cx.request_frame();
        }
        // Centered in the padded box, scaled about the center.
        let side = self.size * k;
        let (cx0, cy0) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let box_ = Rect::new(cx0 - side / 2.0, cy0 - side / 2.0, side, side);
        let content = cx
            .state
            .get::<IconState>()
            .emphasis
            .as_ref()
            .map_or(Ink::Content, |e| e.2);
        let c = cx.color(if self.color == Ink::Content {
            content
        } else {
            self.color
        });
        let shape = match &self.flipped {
            Some(f) if cx.direction().is_rtl() => f,
            _ => &self.shape,
        };
        cx.shape(
            shape,
            box_,
            if self.enabled { c } else { c.alpha(c.a * 0.4) },
        );
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if !self.enabled {
            cx.state.get::<IconState>().tap = Tap::default();
            return;
        }
        let Some(f) = &self.on_click else { return };
        let (fire, changed) = Tap::feed(ev, cx, |s: &mut IconState| &mut s.tap);
        if changed {
            cx.request_redraw();
        }
        if fire {
            f(cx);
        }
    }
}
