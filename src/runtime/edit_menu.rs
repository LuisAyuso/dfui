//! The menu of cut, copy, paste and select all a text field opens on a long
//! press or a right click. The runtime draws it over everything, like the
//! focus ring, so it escapes any clip and needs no overlay host.

use crate::icons;
use crate::path::Shape;
use crate::render::{Color, Rect, Scene};
use crate::text::{Font, Text, Type};
use crate::theme::{Elevation, TextSize, Theme};
use crate::widget::Edits;

/// How the edit menu of text fields looks; return one from
/// [`App::edit_menu`](crate::App::edit_menu). The field decides which actions
/// it offers, e.g. no Copy for a password. While the clipboard has no text,
/// three dots stand in for paste.
///
/// ```
/// use dfui::{EditItem, EditMenu, icons};
///
/// EditMenu {
///     copy: EditItem::IconText(icons::copy(), "Copy".into()),
///     paste: EditItem::Text("Paste".into()),
///     ..EditMenu::default()
/// };
/// ```
#[derive(Clone)]
pub struct EditMenu {
    pub layout: MenuLayout,
    pub cut: EditItem,
    pub copy: EditItem,
    pub paste: EditItem,
    pub select_all: EditItem,
}

/// Icons from [`icons`] in a bar.
impl Default for EditMenu {
    fn default() -> Self {
        EditMenu {
            layout: MenuLayout::Horizontal,
            cut: EditItem::Icon(icons::cut()),
            copy: EditItem::Icon(icons::copy()),
            paste: EditItem::Icon(icons::paste()),
            select_all: EditItem::Icon(icons::select_all()),
        }
    }
}

/// Which way the items of an [`EditMenu`] run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuLayout {
    /// A bar, or [`Vertical`](Self::Vertical) where it doesn't fit the window.
    #[default]
    Horizontal,
    /// One item per row.
    Vertical,
}

/// What an [`EditMenu`] shows for one action. A [`Shape`] is an icon from
/// [`icons`] or one of your own, converted by `svg2path`.
#[derive(Clone)]
pub enum EditItem {
    Icon(Shape),
    Text(String),
    IconText(Shape, String),
}

impl EditItem {
    fn parts(&self) -> (Option<&Shape>, Option<&str>) {
        match self {
            EditItem::Icon(s) => (Some(s), None),
            EditItem::Text(t) => (None, Some(t)),
            EditItem::IconText(s, t) => (Some(s), Some(t)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Edit {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// Height of an item and its least width, logical px: a touch target.
const CELL: f32 = 48.0;
const ICON: f32 = 20.0;
const DOT: f32 = 3.5;
/// Before and after an item's content.
const PAD: f32 = (CELL - ICON) / 2.0;
/// Between an icon and its label.
const SPACE: f32 = 8.0;
/// Between the menu and the field, and the window's edges.
const GAP: f32 = 8.0;
const FONT: Font = Font::DEFAULT;
const SIZE: TextSize = TextSize::Label;

struct Item {
    edit: Edit,
    show: EditItem,
    width: f32,
}

pub(crate) struct Menu {
    /// The field it acts on.
    pub id: u64,
    /// Where it was asked for, to ask again after select all.
    pub at: (f32, f32),
    field: Rect,
    items: Vec<Item>,
    layout: MenuLayout,
    /// The field's fonts, sizes and direction.
    kind: Type,
    /// The clipboard has text; without, three dots stand in for paste.
    pub can_paste: bool,
    pub pressed: Option<usize>,
    pub hovered: Option<usize>,
}

impl Menu {
    /// `None` when there is nothing to offer. `text` is set to the field's type.
    pub fn new(
        id: u64,
        field: Rect,
        at: (f32, f32),
        e: Edits,
        look: EditMenu,
        text: &Text,
    ) -> Option<Menu> {
        let all = [
            (e.cut, Edit::Cut, look.cut),
            (e.copy, Edit::Copy, look.copy),
            (e.paste, Edit::Paste, look.paste),
            (e.select_all, Edit::SelectAll, look.select_all),
        ];
        let items: Vec<Item> = (all.into_iter().filter(|o| o.0))
            .map(|(_, edit, show)| {
                let (icon, label) = show.parts();
                let label = label.map(|l| text.layout(l, FONT, SIZE, None).width);
                let icon = icon.map(|_| ICON);
                let space = icon.and(label).map_or(0.0, |_| SPACE);
                let w = 2.0 * PAD + icon.unwrap_or(0.0) + space + label.unwrap_or(0.0);
                let width = w.max(CELL);
                Item { edit, show, width }
            })
            .collect();
        (!items.is_empty()).then_some(Menu {
            id,
            at,
            field,
            items,
            layout: look.layout,
            kind: text.current_type(),
            can_paste: true,
            pressed: None,
            hovered: None,
        })
    }

    fn bar(&self) -> f32 {
        self.items.iter().map(|i| i.width).sum()
    }

    fn vertical(&self, window: Rect) -> bool {
        self.layout == MenuLayout::Vertical || self.bar() > window.w - 2.0 * GAP
    }

    /// Above the field at the press, or below it without room above; inside `window`.
    pub fn rect(&self, window: Rect) -> Rect {
        let (w, h) = match self.vertical(window) {
            true => {
                let widest = self.items.iter().fold(0.0f32, |w, i| w.max(i.width));
                (
                    widest.min(window.w - 2.0 * GAP),
                    CELL * self.items.len() as f32,
                )
            }
            false => (self.bar(), CELL),
        };
        let (left, top) = (window.x + GAP, window.y + GAP);
        let x = (self.at.0 - w / 2.0)
            .min(window.x + window.w - GAP - w)
            .max(left);
        let above = self.field.y - GAP - h;
        let y = if above >= top {
            above
        } else {
            (self.field.y + self.field.h + GAP)
                .min(window.y + window.h - GAP - h)
                .max(top)
        };
        Rect::new(x, y, w, h)
    }

    /// Where item `i` is.
    pub fn cell(&self, window: Rect, i: usize) -> Rect {
        let r = self.rect(window);
        if self.vertical(window) {
            return Rect::new(r.x, r.y + CELL * i as f32, r.w, CELL);
        }
        let before: f32 = self.items[..i].iter().map(|i| i.width).sum();
        let w = self.items[i].width;
        self.mirror(r, Rect::new(r.x + before, r.y, w, CELL))
    }

    fn mirror(&self, within: Rect, r: Rect) -> Rect {
        match self.kind.2 {
            true => Rect::new(2.0 * within.x + within.w - r.x - r.w, r.y, r.w, r.h),
            false => r,
        }
    }

    /// The item under (`x`, `y`).
    pub fn hit(&self, window: Rect, x: f32, y: f32) -> Option<usize> {
        (0..self.items.len()).find(|&i| self.cell(window, i).contains(x, y))
    }

    pub(crate) fn enabled(&self, i: usize) -> bool {
        self.can_paste || self.items[i].edit != Edit::Paste
    }

    pub fn item(&self, i: usize) -> Edit {
        self.items[i].edit
    }

    pub fn paint(&self, scene: &mut Scene, text: &mut Text, theme: &Theme, window: Rect) {
        text.use_type(self.kind);
        let r = self.rect(window);
        let radius = CELL / 2.0;
        scene.shadow(r, radius, theme.elevate(Elevation::High), window);
        scene.shape(r, radius, theme.surface, 0.0, Color::TRANSPARENT, window);
        let lit = self.pressed.or(self.hovered);
        let line = text.line_height(FONT, SIZE);
        for (i, item) in self.items.iter().enumerate() {
            let c = self.cell(window, i);
            if lit == Some(i) {
                let spot = Rect::new(c.x + 4.0, c.y + 4.0, c.w - 8.0, c.h - 8.0);
                let a = if self.pressed.is_some() { 0.14 } else { 0.08 };
                scene.shape(
                    spot,
                    spot.h / 2.0,
                    theme.ink.alpha(a),
                    0.0,
                    Color::TRANSPARENT,
                    window,
                );
            }
            if !self.enabled(i) {
                for k in [-1.0, 0.0, 1.0] {
                    let (x, y) = (c.x + c.w / 2.0 + 6.0 * k, c.y + c.h / 2.0);
                    let dot = Rect::new(x - DOT / 2.0, y - DOT / 2.0, DOT, DOT);
                    let none = Color::TRANSPARENT;
                    scene.shape(dot, DOT / 2.0, theme.muted, 0.0, none, window);
                }
                continue;
            }
            let (icon, label) = item.show.parts();
            let mut x = c.x + PAD;
            if let Some(shape) = icon {
                let at = Rect::new(x, c.y + (c.h - ICON) / 2.0, ICON, ICON);
                text.draw_shape(shape, self.mirror(c, at), theme.ink, window, scene);
                x += ICON + SPACE;
            }
            if let Some(label) = label {
                // Cut with "…" in a window too narrow for it.
                let room = c.x + c.w - PAD - x;
                let label = text.truncate(label, FONT, SIZE, room + 0.5, 1);
                let w = text.layout(&label, FONT, SIZE, None).width;
                let at = self.mirror(c, Rect::new(x, c.y + (c.h - line) / 2.0, w, line));
                let origin = (at.x, at.y);
                text.draw(&label, FONT, SIZE, None, origin, theme.ink, window, scene);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Edits = Edits {
        cut: true,
        copy: true,
        paste: true,
        select_all: true,
    };

    fn menu(look: EditMenu, text: &Text) -> Menu {
        let field = Rect::new(16.0, 300.0, 300.0, 40.0);
        Menu::new(1, field, (100.0, 320.0), ALL, look, text).unwrap()
    }

    fn labelled(layout: MenuLayout) -> EditMenu {
        EditMenu {
            layout,
            cut: EditItem::Text("Cut".into()),
            copy: EditItem::IconText(icons::copy(), "Copy".into()),
            ..EditMenu::default()
        }
    }

    #[test]
    fn items_are_as_wide_as_their_content_and_tile_the_menu() {
        let t = Text::default();
        let window = Rect::new(0.0, 0.0, 400.0, 700.0);
        for layout in [MenuLayout::Horizontal, MenuLayout::Vertical] {
            for rtl in [false, true] {
                t.set_rtl(rtl);
                let m = menu(labelled(layout), &t);
                let r = m.rect(window);
                assert!(r.y + r.h <= 300.0 - GAP, "above the field");
                for i in 0..4 {
                    let c = m.cell(window, i);
                    assert!(c.w >= CELL && c.h == CELL);
                    let mid = (c.x + c.w / 2.0, c.y + c.h / 2.0);
                    assert_eq!(m.hit(window, mid.0, mid.1), Some(i));
                    assert!(r.contains(mid.0, mid.1));
                }
                let area = (0..4).map(|i| m.cell(window, i).w * CELL).sum::<f32>();
                assert!((area - r.w * r.h).abs() < 0.1, "no gaps");
                let first = m.cell(window, 0);
                match layout {
                    MenuLayout::Vertical => assert_eq!(first.y, r.y),
                    _ if rtl => assert!((first.x + first.w - r.x - r.w).abs() < 0.01),
                    _ => assert_eq!(first.x, r.x),
                }
            }
        }
    }

    #[test]
    fn a_bar_too_wide_for_the_window_turns_vertical() {
        let t = Text::default();
        let long = |s: &str| EditItem::IconText(icons::copy(), s.into());
        let look = || EditMenu {
            layout: MenuLayout::Horizontal,
            cut: long("Ausschneiden"),
            copy: long("Kopieren"),
            paste: long("Einfügen"),
            select_all: long("Alles auswählen"),
        };
        let wide = menu(look(), &t).rect(Rect::new(0.0, 0.0, 900.0, 700.0));
        assert_eq!(wide.h, CELL);
        for w in [360.0, 100.0] {
            let window = Rect::new(0.0, 0.0, w, 700.0);
            let r = menu(look(), &t).rect(window);
            assert_eq!(r.h, 4.0 * CELL);
            assert!(r.x >= GAP && r.x + r.w <= w - GAP, "inside {w}");
        }
    }

    #[test]
    fn without_room_above_or_below_it_stays_in_the_window() {
        let t = Text::default();
        let window = Rect::new(0.0, 0.0, 400.0, 400.0);
        let mut m = menu(labelled(MenuLayout::Vertical), &t);
        m.field.y = 180.0;
        let r = m.rect(window);
        assert!(r.y >= GAP && r.y + r.h <= 400.0 - GAP);
    }
}
