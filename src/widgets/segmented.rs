use crate::theme::Elevation;
use crate::theme::{Rounding, TextSize};
use crate::tokens;
use std::hash::Hash;
use std::time::Duration;

use taffy::util::ResolveOrZero;
use taffy::{AvailableSpace, LengthPercentage, Size, Style};

use super::Styled;
use super::label::weight;
use crate::anim::{Animated, Lerp, ease};
use crate::kinetic::Drag;
use crate::render::{Radius, Rect};
use crate::text::{Font, Text};
use crate::theme::{Ink, Role};
use crate::widget::{Element, Event, EventCx, Focus, Key, OnChange, PaintCx, Widget};

const WEIGHTS: (Font, Font) = (Font::DEFAULT, Font::BOLD);
const SLIDE: Duration = tokens::motion::MEDIUM;
/// Regular to bold and back, for tab labels.
const WEIGHT: Duration = tokens::motion::MEDIUM;
/// Like Material's and Fluent's tabs: six labels fit across a phone.
const SIZE: TextSize = TextSize::Label;
/// Room on each side of a tab's regular label, enough for it to turn bold
/// (DejaVu Sans Bold is up to ~8 px wider at this size); spare width is
/// shared out on top.
const TAB_PAD: f32 = 5.0;
/// Space between the segmented track and the selected option's indicator.
const PAD: f32 = 4.0;
/// Least width a tab other than the selected one shortens to, a few letters
/// and "…"; past that the bar scrolls.
const MIN_TAB: f32 = 40.0;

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
    /// How far a tab bar wider than its box is scrolled, px.
    scroll: f32,
    drag: Drag,
    /// The selection last scrolled into view.
    shown: Option<usize>,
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
/// selected label turns bold, morphing glyph by glyph. Short of room, the
/// other tabs cut their labels with "…" while the selected one stays whole,
/// and past that the bar scrolls sideways.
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

    /// The narrowest content width: segments as wide as the widest bold
    /// label, with a little room each side; tabs scroll, so one tab.
    fn least(&self, text: &Text) -> f32 {
        let bold = |l: &String| text.layout(l, Font::BOLD, SIZE, None).width;
        match self.look {
            Look::Tabs => MIN_TAB,
            Look::Segmented => {
                let widest = self.labels.iter().map(bold).fold(0.0, f32::max);
                (widest + 2.0 * PAD) * self.labels.len() as f32
            }
        }
    }

    /// Each option's width in `room`. Spare width is shared out equally;
    /// short of it, tabs other than the selected one shorten alike, down to
    /// [`MIN_TAB`], and the bar overflows past that.
    fn widths(&self, text: &Text, room: f32) -> Vec<f32> {
        let n = self.labels.len().max(1) as f32;
        let natural = match self.look {
            Look::Tabs => self.natural(text),
            Look::Segmented => vec![0.0; self.labels.len()],
        };
        let spare = room - natural.iter().sum::<f32>();
        if spare >= 0.0 {
            return natural.into_iter().map(|w| w + spare / n).collect();
        }
        let mut others: Vec<f32> = (natural.iter().enumerate())
            .filter(|&(i, _)| i != self.selected)
            .map(|(_, &w)| w)
            .collect();
        others.sort_by(f32::total_cmp);
        // The widest tabs shorten to one cap, which spends what's left.
        let mut budget = room - natural.get(self.selected).copied().unwrap_or(0.0);
        let mut cap = f32::INFINITY;
        for (j, &w) in others.iter().enumerate() {
            let left = (others.len() - j) as f32;
            if w * left > budget {
                cap = budget / left;
                break;
            }
            budget -= w;
        }
        let cap = cap.max(MIN_TAB);
        (natural.iter().enumerate())
            .map(|(i, &w)| if i == self.selected { w } else { w.min(cap) })
            .collect()
    }

    /// Content box, each option's (x, width) scrolled by `scroll`, and the
    /// furthest the options scroll.
    fn slots(&self, text: &Text, r: Rect, scroll: f32) -> (Rect, Vec<(f32, f32)>, f32) {
        let c = self.content(r);
        let widths = self.widths(text, c.w);
        let max = (widths.iter().sum::<f32>() - c.w).max(0.0);
        let mut x = c.x - scroll.clamp(0.0, max);
        let slots = widths
            .into_iter()
            .map(|w| {
                x += w;
                (x - w, w)
            })
            .collect();
        (c, slots, max)
    }

    fn index_at(&self, text: &Text, r: Rect, scroll: f32, x: f32) -> usize {
        let (_, slots, _) = self.slots(text, r, scroll);
        let i = slots.iter().position(|&(sx, w)| x < sx + w);
        i.unwrap_or(slots.len()).min(slots.len().saturating_sub(1))
    }

    /// A tab's label at weight `t`, centered in its slot and cut with "…"
    /// to fit it.
    fn tab_label(&self, cx: &mut PaintCx, l: &str, t: f32, slot: (f32, f32), y: f32) {
        let c = cx.theme.muted.lerp(cx.color(self.accent), t);
        let l = cx.truncate(l, Font::DEFAULT, SIZE, slot.1 - 2.0 * TAB_PAD, 1);
        weight(cx, &l, WEIGHTS, SIZE, c, t, slot, y, true);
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
            Look::Segmented => tokens::radius::PILL.into(),
            Look::Tabs => Rounding::Small,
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
        let s = cx.state.get::<SegState>();
        let (_, slots, max) = self.slots(cx.text, r, 0.0);
        if let Some(o) = s.drag.fling(now, max) {
            s.scroll = o;
        }
        // A newly selected tab scrolls fully into view.
        if s.shown != Some(self.selected)
            && let Some(&(x, w)) = slots.get(self.selected)
        {
            let c = self.content(r);
            s.scroll = s.scroll.max(x + w - c.x - c.w).min(x - c.x);
            s.shown = Some(self.selected);
        }
        s.scroll = s.scroll.clamp(0.0, max);
        let flinging = s.drag.flinging();
        let (c, slots, _) = self.slots(cx.text, r, s.scroll);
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
        if moving || flinging {
            cx.request_frame();
        }
        let Some(&last) = slots.last() else { return };
        let (i, f) = (at.floor() as usize, at.fract());
        let (ax, aw) = slots.get(i).copied().unwrap_or(last);
        let (bx, bw) = slots.get(i + 1).copied().unwrap_or((ax, aw));
        let (x, w) = (ax.lerp(bx, f), aw.lerp(bw, f));
        match self.look {
            Look::Segmented => {
                cx.fill(r, Rounding::Medium, cx.theme.track);
                let ind = cx.mirror(Rect::new(x, c.y, w, c.h));
                // Concentric with the track: its radius less its padding. Only
                // the sides on the track's ends round; a side facing another
                // option is flat, easing between the two as it slides.
                let r = cx.theme.round(Rounding::Medium).inset(PAD);
                let last = slots.len().saturating_sub(1) as f32;
                let left = (1.0 - at).clamp(0.0, 1.0);
                let right = (at - last + 1.0).clamp(0.0, 1.0);
                let (left, right) = match cx.direction().is_rtl() {
                    true => (right, left),
                    false => (left, right),
                };
                let radius = Radius::new(
                    r.top_left * left,
                    r.top_right * right,
                    r.bottom_right * right,
                    r.bottom_left * left,
                );
                cx.shadow(ind, radius, Elevation::Low);
                cx.fill(ind, radius, cx.theme.surface);
            }
            Look::Tabs => {
                cx.fill(
                    Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0),
                    0.0,
                    cx.theme.divider,
                );
            }
        }
        let y = c.y + (c.h - cx.text.line_height(Font::DEFAULT, SIZE)) / 2.0;
        cx.with_clip(r, |cx| {
            if self.look == Look::Tabs {
                let line = cx.mirror(Rect::new(x, r.y + r.h - 3.0, w, 3.0));
                cx.fill(line, 1.5, cx.color(self.accent));
            }
            for ((l, &(x, w)), t) in self.labels.iter().zip(&slots).zip(weights) {
                let slot = cx.mirror(Rect::new(x, y, w, 0.0));
                let slot = (slot.x, slot.w);
                match self.look {
                    Look::Tabs => self.tab_label(cx, l, t, slot, y),
                    Look::Segmented => weight(cx, l, WEIGHTS, SIZE, cx.theme.ink, t, slot, y, true),
                }
            }
        });
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if let Event::Key(k) = ev
            && cx.focused
        {
            let last = self.labels.len().saturating_sub(1);
            let i = match cx.mirror_key(*k) {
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
        let (r, now) = (cx.rect, cx.now);
        let (_, _, max) = self.slots(cx.text, r, 0.0);
        cx.with_state(|s: &mut SegState, cx| match *ev {
            Event::PointerDown { x, y } if cx.hit(x, y) => {
                // Catching a fling isn't a tap on a tab.
                let caught = s.drag.flinging();
                let x = cx.mirror_x(x);
                s.pressed = (!caught).then(|| self.index_at(cx.text, r, s.scroll, x));
                s.drag.down(x, s.scroll, now);
            }
            Event::PointerMove { x, .. } if max > 0.0 => {
                if let Some(o) = s.drag.moved(cx.mirror_x(x), now) {
                    s.scroll = o.clamp(0.0, max);
                    s.pressed = None;
                    cx.capture();
                    cx.request_redraw();
                }
            }
            Event::PointerUp { x, y } => {
                let pressed = s.pressed.take();
                let along = cx.mirror_x(x);
                if s.drag.up(along, s.scroll, now) {
                    cx.request_redraw();
                    return;
                }
                let i = self.index_at(cx.text, r, s.scroll, along);
                if cx.hit(x, y)
                    && pressed == Some(i)
                    && i != self.selected
                    && let Some(f) = &self.on_change
                {
                    f(cx, i);
                }
            }
            Event::Wheel { x, y, dx, dy } if max > 0.0 && cx.hit(x, y) => {
                let along = |dx: f32| if cx.direction().is_rtl() { -dx } else { dx };
                s.drag.stop();
                s.scroll = (s.scroll + if dx != 0.0 { along(dx) } else { dy }).clamp(0.0, max);
                cx.request_redraw();
                cx.stop();
            }
            Event::Cancel => {
                s.pressed = None;
                s.drag.cancel();
            }
            _ => {}
        })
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
        let (_, slots, _) = t.slots(&text, r, 0.0);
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
                assert_eq!(t.index_at(&text, r, 0.0, px), i, "{l} at {px}");
            }
        }
    }

    #[test]
    fn short_of_room_other_tabs_shorten_then_the_bar_scrolls() {
        let labels = ["Basics", "Controls", "Motion", "Cards", "Async", "Images"];
        let text = Text::default();
        let bold = |l: &str| text.layout(l, Font::BOLD, SIZE, None).width;
        for (room, scrolls) in [(330.0, false), (200.0, true)] {
            let t = tabs(labels, 1);
            let r = Rect::new(0.0, 0.0, room, 44.0);
            let (_, slots, max) = t.slots(&text, r, 0.0);
            assert!(
                slots[1].1 >= bold("Controls"),
                "the selected one stays whole"
            );
            let others = slots.iter().enumerate().filter(|&(i, _)| i != 1);
            let natural = t.natural(&text);
            let floor = |i: usize| natural[i].min(MIN_TAB) - 0.01;
            assert!(others.clone().all(|(i, s)| s.1 >= floor(i)));
            assert_eq!(max > 0.0, scrolls, "at {room}");
            if !scrolls {
                let end = slots[5].0 + slots[5].1;
                assert!((end - room).abs() < 0.01, "fills {room} exactly: {end}");
                assert!(others.clone().any(|(i, s)| s.1 < natural[i]));
            }
            // Scrolled to its end, the last tab is under the bar's right edge.
            assert_eq!(t.index_at(&text, r, max, room - 1.0), 5);
        }
    }
}
