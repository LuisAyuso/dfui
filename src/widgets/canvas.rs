use taffy::Style;

use super::Styled;
use crate::widget::{Element, PaintCx, Widget};

/// A box painted by a closure; see [`canvas`].
pub struct Canvas {
    paint: Box<dyn Fn(&mut PaintCx)>,
    style: Style,
}

/// A box that `paint` draws, in `cx.rect`: decorations, a sparkline, a dashed
/// frame. It has no size of its own, so give it one, or lay it under its
/// siblings with `.absolute().inset(0.0)`; it takes no input. Make a
/// [`Shape`](crate::Shape) outside the closure for outlines that don't change.
#[doc = example!("canvas")]
pub fn canvas(paint: impl Fn(&mut PaintCx) + 'static) -> Canvas {
    Canvas {
        paint: Box::new(paint),
        style: Style::default(),
    }
}

impl From<Canvas> for Element {
    fn from(w: Canvas) -> Self {
        Element::new(w)
    }
}

impl Styled for Canvas {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Canvas {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn paint(&self, cx: &mut PaintCx) {
        (self.paint)(cx);
    }
}
