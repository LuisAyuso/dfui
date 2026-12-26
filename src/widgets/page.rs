use crate::theme::TextSize;
use std::rc::Rc;

use taffy::{AlignItems, JustifyContent};

use super::{Label, Styled, column, icon_button, on_back, row, text};
use crate::icons;
use crate::text::Font;
use crate::widget::{Element, EventCx};

type Action = Rc<dyn Fn(&mut EventCx)>;

enum Lead {
    Back(Action),
    Menu(Action),
}

/// A screen: a header row (a back or menu button, `title`, then any actions)
/// above the body, padded and filling its parent. `title` is any widget: a
/// [`heading`], or tabs.
#[doc = example!("page")]
pub fn page(title: impl Into<Element>) -> Page {
    Page {
        title: title.into(),
        lead: None,
        actions: Vec::new(),
        body: Vec::new(),
    }
}

/// Bold text sized for a [`page`] title.
pub fn heading(s: impl Into<String>) -> Label {
    text(s).font(Font::BOLD).size(TextSize::Headline)
}

/// A screen built by [`page`].
pub struct Page {
    title: Element,
    lead: Option<Lead>,
    actions: Vec<Element>,
    body: Vec<Element>,
}

impl Page {
    /// An arrow before the title that runs `f`, which Escape and the
    /// Android back button run too, as [`on_back`] does.
    pub fn back(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.lead = Some(Lead::Back(Rc::new(f)));
        self
    }

    /// A menu button before the title that runs `f`, e.g. showing a `drawer`.
    pub fn menu(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.lead = Some(Lead::Menu(Rc::new(f)));
        self
    }

    /// Adds `e` at the end of the header, e.g. a settings `icon_button`.
    pub fn action(mut self, e: impl Into<Element>) -> Self {
        self.actions.push(e.into());
        self
    }

    /// Adds `e` to the body, below the header and the children before it.
    pub fn child(mut self, e: impl Into<Element>) -> Self {
        self.body.push(e.into());
        self
    }

    /// Adds each of `items` to the body.
    pub fn children<E: Into<Element>>(mut self, items: impl IntoIterator<Item = E>) -> Self {
        self.body.extend(items.into_iter().map(Into::into));
        self
    }
}

impl From<Page> for Element {
    fn from(p: Page) -> Element {
        let (lead, back) = match p.lead {
            Some(Lead::Back(f)) => {
                let g = f.clone();
                (
                    Some((icon_button(&icons::back()).directional(), f)),
                    Some(on_back(move |cx| g(cx))),
                )
            }
            Some(Lead::Menu(f)) => (Some((icon_button(&icons::menu()), f)), None),
            None => (None, None),
        };
        let lead = lead.map(|(icon, f)| icon.on_click(move |cx| f(cx)));
        let actions = (!p.actions.is_empty()).then(|| {
            row(p.actions)
                .gap(4.0)
                .grow(1.0)
                .justify(JustifyContent::END)
        });
        let head = row([lead.into(), p.title, actions.into()])
            .align(AlignItems::CENTER)
            .gap(4.0);
        column([back.into(), head.into()].into_iter().chain(p.body))
            .gap(12.0)
            .padding(16.0)
            .fill()
            .into()
    }
}
