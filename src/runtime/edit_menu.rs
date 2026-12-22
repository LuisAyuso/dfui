//! The bar of cut, copy, paste and select-all icons a text field opens on a
//! long press or a right click. The runtime draws it over everything, like
//! the focus ring, so it escapes any clip and needs no overlay host.

use crate::path::Shape;
use crate::render::{Color, Rect, Scene};
use crate::text::Text;
use crate::theme::{Elevation, Theme};
use crate::widget::Edits;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Edit {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// Side of an item, logical px: a touch target.
const CELL: f32 = 48.0;
const ICON: f32 = 20.0;
/// Between the bar and the field.
const GAP: f32 = 8.0;

thread_local! {
    static ICONS: [Shape; 4] = [
        include_bytes!("../../assets/icons/cut.path").as_slice(),
        include_bytes!("../../assets/icons/copy.path"),
        include_bytes!("../../assets/icons/paste.path"),
        include_bytes!("../../assets/icons/select_all.path"),
    ]
    .map(|b| Shape::from_bytes(b).expect("bundled icon"));
}

pub(crate) struct Menu {
    /// The field it acts on.
    pub id: u64,
    /// Where it was asked for, to ask again after select all.
    pub at: (f32, f32),
    field: Rect,
    items: Vec<Edit>,
    pub pressed: Option<usize>,
    pub hovered: Option<usize>,
}

impl Menu {
    /// `None` when there is nothing to offer.
    pub fn new(id: u64, field: Rect, at: (f32, f32), e: Edits) -> Option<Menu> {
        let all = [
            (e.cut, Edit::Cut),
            (e.copy, Edit::Copy),
            (e.paste, Edit::Paste),
            (e.select_all, Edit::SelectAll),
        ];
        let items: Vec<Edit> = all.into_iter().filter(|o| o.0).map(|o| o.1).collect();
        (!items.is_empty()).then_some(Menu {
            id,
            at,
            field,
            items,
            pressed: None,
            hovered: None,
        })
    }

    /// Above the field at the press, or below it without room above; inside `window`.
    pub fn rect(&self, window: Rect) -> Rect {
        let (w, h) = (CELL * self.items.len() as f32, CELL);
        let lo = window.x + GAP;
        let x = (self.at.0 - w / 2.0)
            .min(window.x + window.w - GAP - w)
            .max(lo);
        let above = self.field.y - GAP - h;
        let y = if above >= window.y + GAP {
            above
        } else {
            self.field.y + self.field.h + GAP
        };
        Rect::new(x, y, w, h)
    }

    /// The item under (`x`, `y`).
    pub fn hit(&self, window: Rect, x: f32, y: f32) -> Option<usize> {
        let r = self.rect(window);
        r.contains(x, y)
            .then(|| (((x - r.x) / CELL) as usize).min(self.items.len() - 1))
    }

    pub fn item(&self, i: usize) -> Edit {
        self.items[i]
    }

    pub fn paint(&self, scene: &mut Scene, text: &mut Text, theme: &Theme, window: Rect) {
        let r = self.rect(window);
        let radius = CELL / 2.0;
        scene.shadow(r, radius, theme.elevate(Elevation::High), window);
        scene.shape(r, radius, theme.surface, 0.0, Color::TRANSPARENT, window);
        let lit = self.pressed.or(self.hovered);
        ICONS.with(|icons| {
            for (i, &e) in self.items.iter().enumerate() {
                let (cx, cy) = (r.x + CELL * (i as f32 + 0.5), r.y + CELL / 2.0);
                if lit == Some(i) {
                    let d = CELL - 8.0;
                    let spot = Rect::new(cx - d / 2.0, cy - d / 2.0, d, d);
                    let a = if self.pressed.is_some() { 0.14 } else { 0.08 };
                    scene.shape(
                        spot,
                        d / 2.0,
                        theme.ink.alpha(a),
                        0.0,
                        Color::TRANSPARENT,
                        window,
                    );
                }
                let at = Rect::new(cx - ICON / 2.0, cy - ICON / 2.0, ICON, ICON);
                text.draw_shape(&icons[e as usize], at, theme.ink, window, scene);
            }
        });
    }
}
