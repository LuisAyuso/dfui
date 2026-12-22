use taffy::AlignItems;

use super::button::Handler;
use super::{Styled, button, column, container, row, text};
use crate::theme::{Role, TextSize};
use crate::widget::{Element, EventCx};

/// A list row built by [`list_row`]; see there.
pub struct ListRow {
    title: String,
    subtitle: Option<String>,
    leading: Option<Element>,
    trailing: Option<Element>,
    on_click: Option<Handler>,
}

/// One row of a list: a title, and optionally a muted subtitle below it,
/// something leading (an icon, an avatar) and something trailing (a chevron,
/// a switch, a time). Title and subtitle keep to one line each, cut with
/// "…", so the trailing part stays on screen; the row is at least 56 px
/// tall, 72 with a subtitle. Put rows in a `list` or a `column`.
#[doc = example!("list_row")]
pub fn list_row(title: impl Into<String>) -> ListRow {
    ListRow {
        title: title.into(),
        subtitle: None,
        leading: None,
        trailing: None,
        on_click: None,
    }
}

impl ListRow {
    /// A second line under the title, smaller and muted.
    pub fn subtitle(mut self, s: impl Into<String>) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    /// Before the title, e.g. an icon or an avatar.
    pub fn leading(mut self, e: impl Into<Element>) -> Self {
        self.leading = Some(e.into());
        self
    }
    /// At the end of the row, e.g. a chevron, a switch or a time.
    pub fn trailing(mut self, e: impl Into<Element>) -> Self {
        self.trailing = Some(e.into());
        self
    }
    /// Makes the whole row tappable, with a press highlight.
    pub fn on_click(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl From<ListRow> for Element {
    fn from(r: ListRow) -> Self {
        let height = if r.subtitle.is_some() { 72.0 } else { 56.0 };
        let mut lines = vec![text(r.title).max_lines(1).into()];
        lines.extend(r.subtitle.map(|s| {
            let s = text(s).max_lines(1).size(TextSize::Label);
            s.color(Role::Muted).into()
        }));
        // Zero least width, so long text gives way to the trailing part.
        let texts = column(lines).gap(2.0).grow(1.0).min_width(0.0).into();
        let side = |e: Element| container(e).shrink(0.0).into();
        let parts = (r.leading.map(side).into_iter())
            .chain([texts])
            .chain(r.trailing.map(side));
        let line = row(parts)
            .align(AlignItems::CENTER)
            .gap(16.0)
            .padding_xy(16.0, 8.0)
            .min_height(height)
            .fill_width();
        match r.on_click {
            Some(f) => {
                let b = button(line).list_item().radius(0.0).padding(0.0);
                b.on_click(f).into()
            }
            None => line.into(),
        }
    }
}
