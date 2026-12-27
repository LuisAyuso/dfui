//! Starter widget set. Composite widgets should be plain functions over these.
//!
//! A blanket `impl<W: Widget> From<W> for Element` is rejected by coherence, so
//! each widget opts in next to its definition. Third-party widgets can do the
//! same or use `Element::new`.

/// A site example (`examples/<name>.rs`) as a doc section: the same
/// code the site shows and runs, compiled as a doc test but not run, since
/// it opens a window.
macro_rules! example {
    ($name:literal) => {
        concat!(
            "\n# Example\n\n```no_run\n",
            include_str!(concat!("../../examples/", $name, ".rs")),
            "```"
        )
    };
}

mod block;
mod builder;
mod button;
mod canvas;
mod chip;
mod container;
mod icon;
mod image;
mod label;
mod list;
mod list_row;
mod number_input;
mod offset;
mod offstage;
mod opacity;
mod overlay;
mod page;
mod progress;
mod provide;
mod radio;
pub(crate) mod scroll;
pub(crate) mod scrollbar;
mod segmented;
mod slider;
mod stateful;
mod store;
mod table;
mod text_input;
mod toggle;
mod tree;

pub(crate) use crate::tokens::CONTROL_HEIGHT;

use taffy::{
    AlignItems, Dimension, FlexWrap, JustifyContent, LengthPercentage, LengthPercentageAuto, Size,
    Style,
};

pub use block::{BlockPointer, block_pointer};
pub use builder::{Builder, Seen, Snapshot, future_builder, stream_builder, watch, watch_all};
pub use button::{Button, Gesture, Tap, button};
pub use canvas::{Canvas, canvas};
pub use chip::{badge, chip, choice_chip};
pub use container::{Container, column, container, row, spacer};
pub use icon::{Icon, icon, icon_button};
pub use image::{Image, image};
pub use label::{Label, text};
pub use list::{List, list};
pub use list_row::{ListRow, list_row};
pub use number_input::{NumberInput, number_input};
pub use offset::{Offset, offset};
pub use offstage::{Offstage, offstage};
pub use opacity::{Opacity, opacity};
pub use overlay::{
    Drawer, Dropdown, OnBack, OnKey, Overlay, Overlays, Shown, backdrop, bottom_sheet, dialog,
    drawer, dropdown, on_back, on_key, overlay, overlays, popup, screen, side_panel, snackbar,
    snackbar_action, tooltip,
};
pub use page::{Page, heading, page};
pub use progress::{
    Progress, Spinner, WaitText, progress, spinner, stacked_progress, wait_bar, wait_text,
};
pub use provide::{Provide, provide};
pub use radio::{Radio, radio};
pub use scroll::{Revealed, Scroll, revealed, scroll};
pub use scrollbar::Scrollbar;
pub use segmented::{Segmented, segmented, tabs};
pub use slider::{Slider, slider};
pub use stateful::{Stateful, stateful, stateful_with};
pub use store::Store;
pub use table::{Column, Table, TableSort, table};
pub use text_input::{TextInput, text_input};
pub use toggle::{Checkbox, Toggle, checkbox, toggle};
pub use tree::{Expanded, tree_view};

/// Flex-layout modifiers shared by every widget that owns a [`Style`].
pub trait Styled: Sized {
    /// The taffy style the modifiers write; also an escape hatch for the rest.
    fn style_mut(&mut self) -> &mut Style;

    /// Space between the box's edges and its children on all sides, logical px.
    fn padding(mut self, p: f32) -> Self {
        self.style_mut().padding = taffy::Rect::length(p);
        self
    }
    /// Padding of `x` left and right and `y` top and bottom, logical px.
    fn padding_xy(mut self, x: f32, y: f32) -> Self {
        let (x, y) = (LengthPercentage::length(x), LengthPercentage::length(y));
        self.style_mut().padding = taffy::Rect {
            left: x,
            right: x,
            top: y,
            bottom: y,
        };
        self
    }
    /// Padding on the top only, logical px, over what `padding` or
    /// `padding_xy` set before it, e.g. clearing the status bar.
    fn padding_top(mut self, p: f32) -> Self {
        self.style_mut().padding.top = LengthPercentage::length(p);
        self
    }
    /// Padding on the right only, logical px; see `padding_top`.
    fn padding_right(mut self, p: f32) -> Self {
        self.style_mut().padding.right = LengthPercentage::length(p);
        self
    }
    /// Padding on the bottom only, logical px; see `padding_top`.
    fn padding_bottom(mut self, p: f32) -> Self {
        self.style_mut().padding.bottom = LengthPercentage::length(p);
        self
    }
    /// Padding on the left only, logical px; see `padding_top`.
    fn padding_left(mut self, p: f32) -> Self {
        self.style_mut().padding.left = LengthPercentage::length(p);
        self
    }
    /// Space between children, along both axes, logical px.
    fn gap(mut self, g: f32) -> Self {
        self.style_mut().gap = Size::length(g);
        self
    }
    /// Share of the parent's spare main-axis space to take; 0 by default.
    /// The content still sets the minimum, so see `fill` around a [`scroll()`].
    /// With a zero size on that axis, siblings split the space by their
    /// shares alone: `height(0.0).grow(1.0)` over `height(0.0).grow(2.0)`
    /// is a third and two thirds.
    fn grow(mut self, g: f32) -> Self {
        self.style_mut().flex_grow = g;
        self
    }
    /// How much to give up when the parent is too small; 1 by default, 0 keeps
    /// the size, e.g. a short label beside a long one in a `row`.
    fn shrink(mut self, s: f32) -> Self {
        self.style_mut().flex_shrink = s;
        self
    }
    /// Fixed width, logical px: wider content overflows it. For badges of equal
    /// width that still grow to fit a long label, use [`min_width`](Self::min_width).
    fn width(mut self, w: f32) -> Self {
        self.style_mut().size.width = Dimension::length(w);
        self
    }
    /// Width over height, e.g. `16.0 / 9.0`: a box with a set width, or one
    /// stretched across a column, takes its height from it. In a row, `fill`
    /// shares out widths after heights are set, so wrap the box instead:
    /// `column([card.aspect(r).into()]).fill()`.
    fn aspect(mut self, ratio: f32) -> Self {
        self.style_mut().aspect_ratio = Some(ratio);
        self
    }
    /// Fixed height, logical px.
    fn height(mut self, h: f32) -> Self {
        self.style_mut().size.height = Dimension::length(h);
        self
    }
    /// Lower bound on the width, logical px; `min_width(0.0)` lets a flex child shrink below its content.
    fn min_width(mut self, w: f32) -> Self {
        self.style_mut().min_size.width = LengthPercentageAuto::length(w);
        self
    }
    /// Lower bound on the height, logical px; `min_height(0.0)` lets a flex child shrink below its content.
    fn min_height(mut self, h: f32) -> Self {
        self.style_mut().min_size.height = LengthPercentageAuto::length(h);
        self
    }
    /// Upper bound on the height, logical px, e.g. a [`scroll()`] that grows with its content up to a point.
    fn max_height(mut self, h: f32) -> Self {
        self.style_mut().max_size.height = LengthPercentageAuto::length(h);
        self
    }
    /// Upper bound on the width, logical px, e.g. a wrapping [`row()`] that
    /// should wrap at a column's width instead of growing to its content.
    fn max_width(mut self, w: f32) -> Self {
        self.style_mut().max_size.width = LengthPercentageAuto::length(w);
        self
    }
    /// Never wider than the parent's content box. A wrapping [`row()`] in a
    /// parent sized by its content (say, centered) otherwise grows to fit
    /// every child on one line and overflows instead of wrapping; give it and
    /// such parents `max_fill_width`.
    fn max_fill_width(mut self) -> Self {
        self.style_mut().max_size.width = LengthPercentageAuto::percent(1.0);
        self
    }
    /// Out of the parent's flow, placed by the `inset_*` modifiers against
    /// the parent's box, and drawn over the flow children before it: a
    /// floating toolbar or a badge. Without insets it stays where the flow
    /// would have put it.
    fn absolute(mut self) -> Self {
        self.style_mut().position = taffy::Position::Absolute;
        self
    }
    /// Distance from the parent's top edge for an [`absolute`](Self::absolute) box, logical px.
    fn inset_top(mut self, p: f32) -> Self {
        self.style_mut().inset.top = LengthPercentageAuto::length(p);
        self
    }
    /// Distance from the parent's right edge for an [`absolute`](Self::absolute) box, logical px.
    fn inset_right(mut self, p: f32) -> Self {
        self.style_mut().inset.right = LengthPercentageAuto::length(p);
        self
    }
    /// Distance from the parent's bottom edge for an [`absolute`](Self::absolute) box, logical px.
    fn inset_bottom(mut self, p: f32) -> Self {
        self.style_mut().inset.bottom = LengthPercentageAuto::length(p);
        self
    }
    /// Distance from the parent's left edge for an [`absolute`](Self::absolute) box, logical px.
    fn inset_left(mut self, p: f32) -> Self {
        self.style_mut().inset.left = LengthPercentageAuto::length(p);
        self
    }
    /// The same distance from all four of the parent's edges for an
    /// [`absolute`](Self::absolute) box, logical px; `inset(0.0)` covers the parent.
    fn inset(mut self, p: f32) -> Self {
        self.style_mut().inset = taffy::Rect::length(p);
        self
    }
    /// Takes the space left along the parent's main axis, and no more: unlike
    /// `grow(1.0)`, the content's size doesn't push the parent. Use it on
    /// every flex box between the window and a [`scroll()`]. In a row, siblings
    /// that all `fill` get equal widths, whatever their content.
    fn fill(mut self) -> Self {
        let s = self.style_mut();
        s.flex_grow = 1.0;
        s.flex_basis = Dimension::length(0.0);
        s.min_size = Size::length(0.0);
        self
    }
    /// As wide as the parent's content box, whatever the flex direction.
    fn fill_width(mut self) -> Self {
        self.style_mut().size.width = Dimension::percent(1.0);
        self
    }
    /// Places children on the cross axis: across a row, along a column.
    fn align(mut self, a: AlignItems) -> Self {
        self.style_mut().align_items = a;
        self
    }
    /// Distributes children and spare space along the main axis.
    fn justify(mut self, j: JustifyContent) -> Self {
        self.style_mut().justify_content = j;
        self
    }
    /// Children that don't fit start a new line instead of shrinking.
    fn wrap(mut self) -> Self {
        self.style_mut().flex_wrap = FlexWrap::Wrap;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Probe(Style);

    impl Styled for Probe {
        fn style_mut(&mut self) -> &mut Style {
            &mut self.0
        }
    }

    #[test]
    fn modifiers_write_style() {
        let s = Probe::default()
            .padding_xy(4.0, 2.0)
            .gap(3.0)
            .grow(1.0)
            .width(10.0)
            .wrap()
            .0;
        let (x, y) = (LengthPercentage::length(4.0), LengthPercentage::length(2.0));
        assert_eq!(
            s.padding,
            taffy::Rect {
                left: x,
                right: x,
                top: y,
                bottom: y
            }
        );
        assert_eq!(s.gap, Size::length(3.0));
        assert_eq!(s.flex_grow, 1.0);
        assert_eq!(s.size.width, Dimension::length(10.0));
        assert_eq!(s.flex_wrap, FlexWrap::Wrap);
        let s = Probe::default().padding(1.0).padding_bottom(5.0).0;
        let (one, five) = (LengthPercentage::length(1.0), LengthPercentage::length(5.0));
        assert_eq!((s.padding.top, s.padding.bottom), (one, five));
    }

    #[test]
    fn position_modifiers_write_style() {
        let s = Probe::default()
            .absolute()
            .inset(0.0)
            .inset_bottom(16.0)
            .max_width(300.0)
            .0;
        let (zero, bottom) = (
            LengthPercentageAuto::length(0.0),
            LengthPercentageAuto::length(16.0),
        );
        assert_eq!(s.position, taffy::Position::Absolute);
        assert_eq!((s.inset.top, s.inset.left), (zero, zero));
        assert_eq!(s.inset.bottom, bottom);
        assert_eq!(s.max_size.width, LengthPercentageAuto::length(300.0));
        let s = Probe::default().max_fill_width().0;
        assert_eq!(s.max_size.width, LengthPercentageAuto::percent(1.0));
    }
}
