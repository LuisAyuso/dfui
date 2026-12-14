use crate::tokens;
use std::hash::Hash;
use std::time::Duration;

use taffy::util::ResolveOrZero;
use taffy::{AvailableSpace, LengthPercentage, Size, Style};

use super::Styled;
use super::label::weight;
use crate::anim::{Animated, Lerp, ease};
use crate::render::{Color, Rect, Shadow};
use crate::text::{Font, Text};
use crate::theme::{Ink, Role};
use crate::widget::{Element, Event, EventCx, Focus, Key, OnChange, PaintCx, Widget};

const SLIDE: Duration = tokens::motion::MEDIUM;
/// Regular to bold and back, for tab labels.
const WEIGHT: Duration = tokens::motion::MEDIUM;
/// Like Material's and Fluent's tabs: six labels fit across a phone.
const SIZE: f32 = tokens::text::LABEL;
/// Room on each side of a tab's regular label, enough for it to turn bold
/// (DejaVu Sans Bold is up to ~8 px wider at this size); spare width is
/// shared out on top.
const TAB_PAD: f32 = 5.0;
/// Space between the segmented track and the selected option's indicator.
const PAD: f32 = 4.0;
const TRACK_RADIUS: f32 = tokens::radius::MEDIUM;

#[derive(Clone, Copy, PartialEq, Hash)]
enum Look {
    Segmented,
    Tabs,
}

#[derive(Default)]
struct SegState {
    /// Option index pressed down, chosen if released over the same one.
    pressed: Option<usize>,
    /// Indicator position in options.
    at: Animated<f32>,
    /// Each tab label's weight: 0 regular, 1 bold.
    weight: Vec<Animated<f32>>,
}

/// A row of options with a sliding indicator under `selected`, whose label
/// turns bold, morphing glyph by glyph.
pub struct Segmented {
    labels: Vec<String>,
    selected: usize,
    look: Look,
    accent: Ink,
    on_change: Option<OnChange<usize>>,
    style: Style,
}

/// Pill-shaped segmented button with equal-width options; the selected
/// one's label is bold.
#[doc = example!("segmented")]
pub fn segmented<S: Into<String>>(
    labels: impl IntoIterator<Item = S>,
    selected: usize,
) -> Segmented {
    Segmented {
        labels: labels.into_iter().map(Into::into).collect(),
        selected,
        look: Look::Segmented,
        accent: Role::Accent.into(),
        on_change: None,
        style: Style {
            padding: taffy::Rect::length(PAD),
            ..Style::default()
        },
    }
}

/// Tab bar with an underline; the app shows the selected tab's content. Each
/// tab is as wide as its label, plus an equal share of the spare width; the
/// selected label turns bold, morphing glyph by glyph.
#[doc = example!("tabs")]
pub fn tabs<S: Into<String>>(labels: impl IntoIterator<Item = S>, selected: usize) -> Segmented {
    Segmented {
        look: Look::Tabs,
        style: Style::default(),
        ..segmented(labels, selected)
    }
}

impl Segmented {
    /// Called with the tapped option's index when it isn't already selected.
    pub fn on_change(mut self, f: impl Fn(&mut EventCx, usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
    /// Color of the selected label and the tab underline; [`Role::Accent`] by default.
    pub fn accent(mut self, c: impl Into<Ink>) -> Self {
        self.accent = c.into();
        self
    }

    fn content(&self, r: Rect) -> Rect {
        let p = self.style.padding;
        let res = |l: LengthPercentage| l.resolve_or_zero(Some(r.w), |_, _| 0.0);
        let (l, t) = (res(p.left), res(p.top));
        Rect::new(
            r.x + l,
            r.y + t,
            r.w - l - res(p.right),
            r.h - t - res(p.bottom),
        )
    }

    /// Width each option needs: tabs fit their label, segments the widest one.
    fn natural(&self, text: &Text) -> Vec<f32> {
        let width = |l: &str, f| text.layout(l, f, SIZE, None).width;
        match self.look {
            Look::Tabs => self
                .labels
                .iter()
                .map(|l| width(l, Font::DEFAULT) + 2.0 * TAB_PAD)
                .collect(),
            Look::Segmented => {
                let w = self.labels.iter().map(|l| width(l, Font::DEFAULT) + 24.0);
                vec![w.fold(0.0, f32::max); self.labels.len()]
            }
        }
    }

    /// The narrowest content width that keeps every label whole: segments
    /// as wide as the widest bold label, with a little room each side.
    fn least(&self, text: &Text) -> f32 {
        let bold = |l: &String| text.layout(l, Font::BOLD, SIZE, None).width;
        match self.look {
            Look::Tabs => self.labels.iter().map(|l| bold(l) + 2.0 * TAB_PAD).sum(),
            Look::Segmented => {
                let widest = self.labels.iter().map(bold).fold(0.0, f32::max);
                (widest + 2.0 * PAD) * self.labels.len() as f32
            }
        }
    }

    /// Content box and each option's (x, width). Spare width is shared out
    /// equally; when the options don't fit, they overflow (and are clipped).
    // ponytail: no horizontal scrolling for tab bars wider than the window yet.
    fn slots(&self, text: &Text, r: Rect) -> (Rect, Vec<(f32, f32)>) {
        let c = self.content(r);
        let n = self.labels.len().max(1) as f32;
        let natural = match self.look {
            Look::Tabs => self.natural(text),
            Look::Segmented => vec![0.0; self.labels.len()],
        };
        let extra = ((c.w - natural.iter().sum::<f32>()) / n).max(0.0);
        let mut x = c.x;
        let slots = natural
            .into_iter()
            .map(|w| {
                let s = (x, w + extra);
                x += w + extra;
                s
            })
            .collect();
        (c, slots)
    }

    fn index_at(&self, text: &Text, r: Rect, x: f32) -> usize {
        let (_, slots) = self.slots(text, r);
        let i = slots.iter().position(|&(sx, w)| x < sx + w);
        i.unwrap_or(slots.len()).min(slots.len().saturating_sub(1))
    }

    /// A tab's label at weight `t`, centered in its slot.
    fn tab_label(&self, cx: &mut PaintCx, l: &str, t: f32, slot: (f32, f32), y: f32) {
        let c = cx.theme.muted.lerp(cx.color(self.accent), t);
        weight(cx, l, SIZE, c, t, slot, y, true);
    }
}

impl From<Segmented> for Element {
    fn from(w: Segmented) -> Self {
        Element::new(w)
    }
}

impl Styled for Segmented {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Segmented {
    fn focus(&self) -> Option<Focus> {
        let radius = match self.look {
            Look::Segmented => tokens::radius::PILL,
            Look::Tabs => tokens::radius::SMALL,
        };
        self.on_change.is_some().then_some(Focus {
            radius,
            keyboard: None,
        })
    }
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure(
        &self,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
        text: &Text,
    ) -> Size<f32> {
        let p = self.style.padding;
        let pad =
            p.top.resolve_or_zero(None, |_, _| 0.0) + p.bottom.resolve_or_zero(None, |_, _| 0.0);
        let h = (super::CONTROL_HEIGHT - pad).max(text.line_height(Font::DEFAULT, SIZE));
        Size {
            width: known.width.unwrap_or(match available.width {
                AvailableSpace::MinContent => self.least(text),
                _ => self.natural(text).iter().sum(),
            }),
            height: known.height.unwrap_or(h),
        }
    }
    fn measure_key(&self) -> u64 {
        crate::idmap::hash((&self.labels, self.look))
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        let (c, slots) = self.slots(cx.text, r);
        let s = cx.state.get::<SegState>();
        s.at.to(self.selected as f32, now, SLIDE, ease::out_cubic);
        s.weight.resize_with(self.labels.len(), Animated::default);
        let mut moving = s.at.running(now);
        let weights: Vec<f32> = (s.weight.iter_mut().enumerate())
            .map(|(i, w)| {
                let bold = if i == self.selected { 1.0 } else { 0.0 };
                w.to(bold, now, WEIGHT, ease::out_cubic);
                moving |= w.running(now);
                w.get(now)
            })
            .collect();
        let at = s.at.get(now);
        if moving {
            cx.request_frame();
        }
        let Some(&last) = slots.last() else { return };
        let (i, f) = (at.floor() as usize, at.fract());
        let (ax, aw) = slots.get(i).copied().unwrap_or(last);
        let (bx, bw) = slots.get(i + 1).copied().unwrap_or((ax, aw));
        let (x, w) = (ax.lerp(bx, f), aw.lerp(bw, f));
        match self.look {
            Look::Segmented => {
                cx.fill(r, TRACK_RADIUS, cx.theme.track);
                let ind = Rect::new(x, c.y, w, c.h);
                let sh = Shadow {
                    color: Color::BLACK.alpha(0.15),
                    offset: (0.0, 1.0),
                    blur: 3.0,
                };
                // Concentric with the track: its radius less its padding.
                let radius = TRACK_RADIUS - PAD;
                cx.shadow(ind, radius, sh);
                cx.fill(ind, radius, cx.theme.surface);
            }
            Look::Tabs => {
                cx.fill(
                    Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0),
                    0.0,
                    cx.theme.divider,
                );
                cx.fill(
                    Rect::new(x, r.y + r.h - 3.0, w, 3.0),
                    1.5,
                    cx.color(self.accent),
                );
            }
        }
        let y = c.y + (c.h - cx.text.line_height(Font::DEFAULT, SIZE)) / 2.0;
        cx.with_clip(r, |cx| {
            for ((l, &slot), t) in self.labels.iter().zip(&slots).zip(weights) {
                match self.look {
                    Look::Tabs => self.tab_label(cx, l, t, slot, y),
                    Look::Segmented => weight(cx, l, SIZE, cx.theme.ink, t, slot, y, true),
                }
            }
        });
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if let Event::Key(k) = ev
            && cx.focused
        {
            let last = self.labels.len().saturating_sub(1);
            let i = match k {
                Key::Left => self.selected.saturating_sub(1),
                Key::Right => (self.selected + 1).min(last),
                _ => return,
            };
            cx.stop();
            if i != self.selected
                && let Some(f) = &self.on_change
            {
                f(cx, i);
            }
            return;
        }
        let r = cx.rect;
        match *ev {
            Event::PointerDown { x, y } if cx.hit(x, y) => {
                let i = self.index_at(cx.text, r, x);
                cx.state.get::<SegState>().pressed = Some(i);
            }
            Event::PointerUp { x, y } => {
                let pressed = cx.state.get::<SegState>().pressed.take();
                let i = self.index_at(cx.text, r, x);
                if cx.hit(x, y)
                    && pressed == Some(i)
                    && i != self.selected
                    && let Some(f) = &self.on_change
                {
                    f(cx, i);
                }
            }
            Event::Cancel => cx.state.get::<SegState>().pressed = None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_slots_hold_their_labels_and_taps_pick_them() {
        // The demo's tabs on a 411 dp phone (a 371 dp bar), which used to
        // overflow equal slots.
        let labels = ["Basics", "Controls", "Motion", "Cards", "Async", "Images"];
        let t = tabs(labels, 0);
        let text = Text::default();
        let r = Rect::new(20.0, 0.0, 371.0, 44.0);
        let (_, slots) = t.slots(&text, r);
        let (first, last) = (slots[0], slots[slots.len() - 1]);
        assert!(
            first.0 >= r.x && last.0 + last.1 <= r.x + r.w + 0.01,
            "fits"
        );
        for (i, (l, &(x, w))) in labels.iter().zip(&slots).enumerate() {
            let label = text.layout(l, Font::BOLD, SIZE, None).width;
            assert!(w >= label, "{l} fits its slot, bold");
            // The middle and both ends of the drawn label pick this tab.
            let mid = x + w / 2.0;
            for px in [mid, mid - label / 2.0 + 1.0, mid + label / 2.0 - 1.0] {
                assert_eq!(t.index_at(&text, r, px), i, "{l} at {px}");
            }
        }
    }
}
