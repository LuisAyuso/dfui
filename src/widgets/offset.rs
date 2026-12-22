use std::time::Duration;

use taffy::{FlexDirection, Style};
use web_time::Instant;

use super::Styled;
use crate::anim::{Animated, ease};
use crate::widget::{Element, PaintCx, Placement, State, Widget};

/// A child drawn moved; see [`offset`].
pub struct Offset {
    child: [Element; 1],
    style: Style,
    to: (f32, f32),
    from: Option<(f32, f32)>,
    ease: Duration,
}

/// `child` drawn `dx`, `dy` logical px away from where layout put it, and
/// taking input there. Layout doesn't change: the child keeps its space and
/// its neighbors stay put, so changing the offset every frame is cheap, e.g.
/// a card following a drag. It isn't clipped to its box.
#[doc = example!("offset")]
pub fn offset(dx: f32, dy: f32, child: impl Into<Element>) -> Offset {
    Offset {
        child: [child.into()],
        style: Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
        to: (dx, dy),
        from: None,
        ease: Duration::ZERO,
    }
}

impl Offset {
    /// Eases changes of the offset over `d` instead of jumping, e.g. a panel
    /// sliding away or a card springing back after a drag.
    pub fn ease(mut self, d: Duration) -> Self {
        self.ease = d;
        self
    }

    /// Starts at `dx`, `dy` when first shown and eases to the set offset, e.g.
    /// `offset(0.0, 0.0, sheet).from(0.0, 300.0).ease(d)` slides a sheet up.
    pub fn from(mut self, dx: f32, dy: f32) -> Self {
        self.from = Some((dx, dy));
        self
    }
}

impl From<Offset> for Element {
    fn from(w: Offset) -> Self {
        Element::new(w)
    }
}

impl Styled for Offset {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

#[derive(Default)]
struct Moved {
    at: Animated<(f32, f32)>,
    started: bool,
}

impl Widget for Offset {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn scrolls(&self) -> bool {
        true
    }
    fn clips(&self) -> bool {
        false
    }
    fn scroll(&self, state: &mut State, _at: Placement, now: Instant) -> Option<(f32, f32)> {
        let Moved { at, started } = state.get::<Moved>();
        if !*started {
            *started = true;
            at.to(
                self.from.unwrap_or(self.to),
                now,
                Duration::ZERO,
                ease::linear,
            );
        }
        at.to(self.to, now, self.ease, ease::out_cubic);
        // Scroll offsets move content the other way.
        let (x, y) = at.get(now);
        Some((-x, -y))
    }
    fn paint(&self, cx: &mut PaintCx) {
        if cx.state.get::<Moved>().at.running(cx.now) {
            cx.request_placement();
        }
    }
}
