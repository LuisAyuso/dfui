use std::time::Duration;

use taffy::{FlexDirection, Style};
use web_time::Instant;

use super::Styled;
use crate::anim::{Animated, ease};
use crate::widget::{Element, State, Widget};

/// A child drawn see-through; see [`opacity`].
pub struct Opacity {
    child: [Element; 1],
    style: Style,
    alpha: f32,
    from: Option<f32>,
    ease: Duration,
}

/// `child` and everything in it drawn at `alpha`, 0 (invisible) to 1. Only
/// the drawing changes: it still takes its space and gets input, so hide
/// with [`offstage`](super::offstage). Overlapping parts of the child each
/// fade on their own and show through one another.
#[doc = example!("opacity")]
pub fn opacity(alpha: f32, child: impl Into<Element>) -> Opacity {
    Opacity {
        child: [child.into()],
        style: Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
        alpha: alpha.clamp(0.0, 1.0),
        from: None,
        ease: Duration::ZERO,
    }
}

impl Opacity {
    /// Eases changes of `alpha` over `d` instead of jumping.
    pub fn ease(mut self, d: Duration) -> Self {
        self.ease = d;
        self
    }

    /// Starts from `alpha` when first shown and eases to the set one, e.g.
    /// `opacity(1.0, page).from(0.0).ease(d)` fades a page in.
    pub fn from(mut self, alpha: f32) -> Self {
        self.from = Some(alpha.clamp(0.0, 1.0));
        self
    }
}

impl From<Opacity> for Element {
    fn from(w: Opacity) -> Self {
        Element::new(w)
    }
}

impl Styled for Opacity {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Opacity {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn opacity(&self, state: &mut State, now: Instant) -> Option<(f32, bool)> {
        let Fade { shown, started } = state.get::<Fade>();
        if !*started {
            *started = true;
            shown.to(
                self.from.unwrap_or(self.alpha),
                now,
                Duration::ZERO,
                ease::linear,
            );
        }
        shown.to(self.alpha, now, self.ease, ease::out_cubic);
        Some((shown.get(now), shown.running(now)))
    }
}

#[derive(Default)]
struct Fade {
    shown: Animated<f32>,
    started: bool,
}
