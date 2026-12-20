use taffy::{FlexDirection, Style};

use super::Styled;
use crate::widget::{Element, Event, EventCx, Widget};

/// Keeps pointer events in its box from reaching what lies under it. A
/// pointer event goes to every widget under the pointer, topmost first, until
/// one calls [`EventCx::stop`]. A tapped button keeps its tap from what lies
/// under it, but a tap between a toolbar's buttons still reaches the page:
/// wrapped in this, the whole toolbar keeps its taps.
pub struct BlockPointer {
    child: [Element; 1],
    style: Style,
}

/// `child`, with pointer events in its box stopped from reaching what's under it;
/// see [`BlockPointer`].
#[doc = example!("block_pointer")]
pub fn block_pointer(child: impl Into<Element>) -> BlockPointer {
    BlockPointer {
        child: [child.into()],
        style: Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    }
}

impl From<BlockPointer> for Element {
    fn from(w: BlockPointer) -> Self {
        Element::new(w)
    }
}

impl Styled for BlockPointer {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for BlockPointer {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if crate::runtime::pointer_at(ev).is_some_and(|(x, y)| cx.hit(x, y)) {
            cx.stop();
        }
    }
}
