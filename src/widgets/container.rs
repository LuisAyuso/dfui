use crate::render::Radius;
use crate::theme::Rounding;
use std::any::Any;
use std::time::Duration;
use web_time::Instant;

use taffy::{Display, FlexDirection, Style};

use super::Styled;
use super::label::Emphasis;
use crate::render::Color;
use crate::theme::Elevation;
use crate::theme::Ink;
use crate::widget::{Element, PaintCx, Widget};

/// Flex box with optional rounded, bordered, shadowed background.
#[doc = example!("layout")]
pub struct Container {
    style: Style,
    children: Vec<Element>,
    bg: Ink,
    radius: Rounding,
    border: (f32, Ink),
    shadow: Option<Elevation>,
    emphasis: Option<Emphasis>,
    pulse: Option<Duration>,
    /// Squares the bottom corners, for a panel on the window's edge.
    pub(super) square_bottom: bool,
}

/// Lays `children` out left to right. A child that may be absent can be an
/// `Option`: `cond.then(|| button(..)).into()`.
pub fn row(children: impl IntoIterator<Item = Element>) -> Container {
    Container {
        style: Style {
            flex_direction: FlexDirection::Row,
            ..Style::default()
        },
        children: children.into_iter().collect(),
        bg: Color::TRANSPARENT.into(),
        radius: Rounding::Fixed(Radius::all(0.0)),
        border: (0.0, Color::TRANSPARENT.into()),
        shadow: None,
        emphasis: None,
        pulse: None,
        square_bottom: false,
    }
}

/// Lays `children` out top to bottom.
pub fn column(children: impl IntoIterator<Item = Element>) -> Container {
    let mut c = row(children);
    c.style.flex_direction = FlexDirection::Column;
    c
}

/// A single child with optional background, radius, border and shadow.
pub fn container(child: impl Into<Element>) -> Container {
    column([child.into()])
}

/// Flexible empty space; `spacer().grow(1.)` pushes siblings apart.
pub fn spacer() -> Container {
    row([])
}

impl Container {
    /// Appends `c` after the existing children.
    pub fn child(mut self, c: impl Into<Element>) -> Self {
        self.children.push(c.into());
        self
    }
    /// Background fill; transparent by default.
    pub fn bg(mut self, c: impl Into<Ink>) -> Self {
        self.bg = c.into();
        self
    }
    /// Default color of the text and icons inside, to contrast with `bg`.
    pub fn content(mut self, c: impl Into<Ink>) -> Self {
        self.emphasis = Some(Emphasis(
            Default::default(),
            Default::default(),
            c.into(),
            false,
        ));
        self
    }
    /// Corners of the background and border: px for all four, four numbers
    /// clockwise from the top left, or a [`Rounding`] of the theme.
    pub fn radius(mut self, r: impl Into<Rounding>) -> Self {
        self.radius = r.into();
        self
    }
    /// Fades the background and border 1 → 0.3 → 1 once every `period`, for
    /// as long as the box is shown, e.g. a status dot that needs attention.
    /// The children don't fade.
    pub fn pulse(mut self, period: Duration) -> Self {
        self.pulse = Some(period);
        self
    }
    /// Border `width` logical px wide, drawn inside the box.
    pub fn border(mut self, width: f32, c: impl Into<Ink>) -> Self {
        self.border = (width, c.into());
        self
    }
    /// Drop shadow under the background, following its `radius`: a [`Shadow`](crate::Shadow)
    /// or an [`Elevation`] of the theme.
    pub fn shadow(mut self, s: impl Into<Elevation>) -> Self {
        self.shadow = Some(s.into());
        self
    }
}

impl From<Container> for Element {
    fn from(w: Container) -> Self {
        Element::new(w)
    }
}

/// A child that may be absent, e.g. `row([title.into(), edit.then(|| save).into()])`.
/// `None` takes no space and no gap, and keeps its slot so later siblings keep their state.
impl<E: Into<Element>> From<Option<E>> for Element {
    fn from(e: Option<E>) -> Self {
        e.map_or_else(
            || {
                let mut none = spacer();
                none.style.display = Display::None;
                none.into()
            },
            Into::into,
        )
    }
}

impl Styled for Container {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Container {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.children
    }
    fn provide(&self) -> Option<&dyn Any> {
        self.emphasis.as_ref().map(|e| e as &dyn Any)
    }
    fn paint(&self, cx: &mut PaintCx) {
        let mut radius = cx.theme.round(self.radius);
        if self.square_bottom {
            (radius.bottom_left, radius.bottom_right) = (0.0, 0.0);
        }
        if let Some(s) = self.shadow {
            cx.shadow(cx.rect, radius, s);
        }
        let mut bg = cx.color(self.bg);
        let mut border = cx.color(self.border.1);
        if let Some(period) = self.pulse.filter(|p| !p.is_zero()) {
            let now = cx.now;
            let start = *cx.state.get::<Option<Instant>>().get_or_insert(now);
            let turn = now.saturating_duration_since(start).as_secs_f32() / period.as_secs_f32();
            let a = 0.65 + 0.35 * (turn * std::f32::consts::TAU).cos();
            (bg.a, border.a) = (bg.a * a, border.a * a);
            cx.request_frame();
        }
        if bg.a > 0.0 || self.border.0 > 0.0 {
            cx.fill_bordered(cx.rect, radius, bg, self.border.0, border);
        }
    }
}
