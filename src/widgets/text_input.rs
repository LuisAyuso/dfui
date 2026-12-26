use crate::theme::{Rounding, TextSize};
use std::borrow::Cow;
use std::ops::Range;
use std::time::Duration;

use taffy::util::ResolveOrZero;
use taffy::{AvailableSpace, LengthPercentage, LengthPercentageAuto, Size, Style};
use unicode_segmentation::UnicodeSegmentation;
use web_time::Instant;

use super::Styled;
use crate::caret::{CaretLine, Spot};
use crate::render::Rect;
use crate::text::{Font, Text};
use crate::theme::{Ink, Role};
use crate::tokens::gesture::{LONG_PRESS, SLOP};
use crate::widget::{
    Edits, Element, Event, EventCx, Focus, Key, Keyboard, OnChange, PaintCx, Widget,
};

use super::button::Handler;

/// Caret and selection anchor in chars, always on grapheme boundaries; the
/// selection is the range between them.
#[derive(Default)]
struct Caret {
    pos: usize,
    /// Shown before the next char, not after the last; see [`Spot`].
    lead: bool,
    anchor: usize,
    dragging: bool,
    /// Start of the blink cycle: the next paint after the caret last moved.
    blink: Option<Instant>,
    /// The value the caret was placed in. Another value, set by the app or
    /// shown by a different field in this slot, puts the caret at its end.
    seen: String,
    /// What an input method is composing over the selection, not yet in the value.
    compose: String,
    /// A press that becomes a long press if held still: where and when.
    press: Option<(f32, f32, Instant)>,
}

const BLINK: Duration = Duration::from_millis(500);

/// Whether an edit from the first value to the second may happen.
type Accept = Box<dyn Fn(&str, &str) -> bool>;

/// Single-line controlled text field: shows `value`, reports edits via `on_change`.
pub struct TextInput {
    value: String,
    placeholder: String,
    font: Font,
    size: TextSize,
    color: Ink,
    accent: Ink,
    keyboard: Keyboard,
    on_change: Option<OnChange<String>>,
    on_submit: Option<Handler>,
    on_blur: Option<Handler>,
    on_arrow: Option<OnChange<Key>>,
    accept: Option<Accept>,
    style: Style,
}

/// Single-line editable text showing `value`; edits arrive in `on_change`.
#[doc = example!("text_input")]
pub fn text_input(value: impl Into<String>) -> TextInput {
    TextInput {
        value: value.into(),
        placeholder: String::new(),
        font: Font::DEFAULT,
        size: TextSize::Body,
        color: Role::Ink.into(),
        accent: Role::Accent.into(),
        keyboard: Keyboard::Text,
        on_change: None,
        on_submit: None,
        on_blur: None,
        on_arrow: None,
        accept: None,
        style: Style {
            padding: taffy::Rect {
                left: LengthPercentage::length(12.0),
                right: LengthPercentage::length(12.0),
                top: LengthPercentage::length(10.0),
                bottom: LengthPercentage::length(10.0),
            },
            min_size: Size {
                width: LengthPercentageAuto::auto(),
                height: LengthPercentageAuto::length(super::CONTROL_HEIGHT),
            },
            ..Style::default()
        },
    }
}

impl TextInput {
    /// Called with the edited value; without it the field is read-only.
    pub fn on_change(mut self, f: impl Fn(&mut EventCx, String) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
    /// Called on Enter while the field is focused.
    pub fn on_submit(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }
    /// Called when the focus leaves the field, by a tap elsewhere or Tab.
    pub fn on_blur(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.on_blur = Some(Box::new(f));
        self
    }
    /// Edits `f(old, new)` refuses leave the value and caret as they were.
    pub(crate) fn accept(mut self, f: impl Fn(&str, &str) -> bool + 'static) -> Self {
        self.accept = Some(Box::new(f));
        self
    }
    /// Takes Up and Down while focused, which otherwise go on to the screen.
    pub(crate) fn on_arrow(mut self, f: impl Fn(&mut EventCx, Key) + 'static) -> Self {
        self.on_arrow = Some(Box::new(f));
        self
    }
    /// Hint shown in [`Role::Muted`] while the value is empty.
    pub fn placeholder(mut self, s: impl Into<String>) -> Self {
        self.placeholder = s.into();
        self
    }
    /// [`Font::DEFAULT`] unless set.
    pub fn font(mut self, f: Font) -> Self {
        self.font = f;
        self
    }
    /// Font size, logical px or one of the theme's; [`TextSize::Body`] by default.
    pub fn size(mut self, s: impl Into<TextSize>) -> Self {
        self.size = s.into();
        self
    }
    /// Text color; [`Role::Ink`] by default.
    pub fn color(mut self, c: impl Into<Ink>) -> Self {
        self.color = c.into();
        self
    }
    /// Color of the caret, selection and focused border; [`Role::Accent`] by default.
    pub fn accent(mut self, c: impl Into<Ink>) -> Self {
        self.accent = c.into();
        self
    }
    /// Shows a dot per char and doesn't copy.
    pub fn password(mut self) -> Self {
        self.keyboard = Keyboard::Password;
        self
    }
    /// The soft keyboard to show; [`Keyboard::Password`] is the same as `password`.
    pub fn keyboard(mut self, k: Keyboard) -> Self {
        self.keyboard = k;
        self
    }

    fn is_password(&self) -> bool {
        self.keyboard == Keyboard::Password
    }

    /// The value as drawn: one dot per char for passwords, so caret
    /// positions (in chars) line up either way.
    fn shown(&self) -> Cow<'_, str> {
        if self.is_password() {
            Cow::Owned("•".repeat(self.value.chars().count()))
        } else {
            Cow::Borrowed(&self.value)
        }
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

    fn line(&self, text: &Text, shown: &str) -> CaretLine {
        CaretLine::new(text, shown, self.font, text.px(self.size))
    }

    /// Char indices where the caret may sit: grapheme cluster boundaries, so
    /// it never lands between a letter and its accent or inside an emoji.
    fn boundaries(&self) -> Vec<usize> {
        let mut n = 0;
        let ends = self.value.graphemes(true).map(|g| {
            n += g.chars().count();
            n
        });
        std::iter::once(0).chain(ends).collect()
    }

    /// The stored caret and anchor, at the end of a value this field didn't write.
    fn caret(&self, c: &mut Caret) -> (usize, usize) {
        let bounds = self.boundaries();
        if c.seen != self.value {
            let end = *bounds.last().unwrap();
            (c.pos, c.anchor, c.seen) = (end, end, self.value.clone());
            c.lead = false;
        }
        let snap = |i: usize| bounds.iter().copied().rfind(|&b| b <= i).unwrap_or(0);
        (c.pos, c.anchor) = (snap(c.pos), snap(c.anchor));
        (c.pos, c.anchor)
    }

    /// Spot nearest to `x`, with the field laid out for a caret at `spot`.
    fn spot_at(&self, text: &Text, r: Rect, spot: Spot, x: f32) -> Spot {
        let c = self.content(r);
        let line = self.line(text, &self.shown());
        line.at(x - c.x + line.shift(spot, c.w))
    }

    /// The word at char `at`, or ending there, as chars; empty between words.
    fn word_at(&self, at: usize) -> Range<usize> {
        let (mut start, mut word) = (0, at..at);
        for w in self.value.split_word_bounds() {
            if start > at {
                break;
            }
            let end = start + w.chars().count();
            if at <= end && w.chars().any(char::is_alphanumeric) {
                word = start..end;
                if at < end {
                    break;
                }
            }
            start = end;
        }
        word
    }

    /// What the edit menu offers over the selection `sel`.
    fn edits(&self, sel: &Range<usize>) -> Edits {
        let copy = !sel.is_empty() && !self.is_password();
        Edits {
            cut: copy,
            copy,
            paste: true,
            select_all: sel.len() < self.value.chars().count(),
        }
    }

    fn byte(&self, caret: usize) -> usize {
        self.value
            .char_indices()
            .nth(caret)
            .map_or(self.value.len(), |(b, _)| b)
    }
}

impl From<TextInput> for Element {
    fn from(w: TextInput) -> Self {
        Element::new(w)
    }
}

impl Styled for TextInput {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for TextInput {
    fn focus(&self) -> Option<Focus> {
        let keyboard = Some(self.keyboard);
        self.on_change.is_some().then_some(Focus {
            radius: Rounding::Medium,
            keyboard,
        })
    }
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure_key(&self) -> u64 {
        crate::idmap::hash((self.font, self.size))
    }
    fn measure(
        &self,
        known: Size<Option<f32>>,
        _available: Size<AvailableSpace>,
        text: &Text,
    ) -> Size<f32> {
        Size {
            width: known.width.unwrap_or(160.0),
            height: known
                .height
                .unwrap_or(text.line_height(self.font, self.size)),
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        let r = cx.rect;
        let (color, accent) = (cx.color(self.color), cx.color(self.accent));
        let (bw, bc) = if cx.focused {
            (2.0, accent)
        } else {
            (1.0, cx.theme.outline)
        };
        cx.fill_bordered(r, Rounding::Medium, cx.theme.surface, bw, bc);

        let c = self.content(r);
        let (caret, anchor) = self.caret(cx.state.get::<Caret>());
        let mut spot = Spot {
            pos: caret,
            lead: cx.state.get::<Caret>().lead,
        };
        let compose = std::mem::take(&mut cx.state.get::<Caret>().compose);
        let mut shown = self.shown();
        // A composition shows in place of the selection, underlined, the caret after it.
        let composing = (cx.focused && !compose.is_empty()).then(|| {
            let (a, b) = (caret.min(anchor), caret.max(anchor));
            let byte = |i| shown.char_indices().nth(i).map_or(shown.len(), |(b, _)| b);
            shown = Cow::Owned(format!(
                "{}{compose}{}",
                &shown[..byte(a)],
                &shown[byte(b)..]
            ));
            spot = Spot {
                pos: a + compose.chars().count(),
                lead: false,
            };
            a..spot.pos
        });
        cx.state.get::<Caret>().compose = compose;
        let line = self.line(cx.text, &shown);
        let shift = line.shift(spot, c.w);
        let h = cx.text.line_height(self.font, self.size);
        let y = c.y + ((c.h - h) / 2.0).max(0.0);
        cx.with_clip(c, |cx| {
            if let Some(k) = &composing {
                for (a, b) in line.spans(k) {
                    let under = Rect::new(c.x + a - shift, y + h - 2.0, b - a, 1.5);
                    cx.fill(under, 0.0, color);
                }
            } else if cx.focused && caret != anchor {
                for (a, b) in line.spans(&(caret.min(anchor)..caret.max(anchor))) {
                    let sel = Rect::new(c.x + a - shift, y, b - a, h);
                    cx.fill(sel, 0.0, accent.alpha(0.25));
                }
            }
            if shown.is_empty() {
                let muted = cx.theme.muted;
                let w = cx
                    .measure(&self.placeholder, self.font, self.size, None)
                    .width;
                let x = match cx.direction().is_rtl() {
                    true => c.x + c.w - w,
                    false => c.x,
                };
                cx.text(&self.placeholder, self.font, self.size, muted, None, (x, y));
            } else {
                cx.text(&shown, self.font, self.size, color, None, (c.x - shift, y));
            }
            if cx.focused {
                let now = cx.now;
                let start = *cx.state.get::<Caret>().blink.get_or_insert(now);
                let phase = now.saturating_duration_since(start).as_millis() / BLINK.as_millis();
                let bar = Rect::new(c.x + line.x(spot) - shift, y, 1.5, h);
                cx.ime_area(bar);
                if phase.is_multiple_of(2) {
                    cx.fill(bar, 0.0, accent);
                }
                cx.request_frame_at(start + BLINK * (phase as u32 + 1));
            }
        });
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if let Event::Key(k) = ev {
            if !cx.focused {
                return;
            }
            // Up and Down go on to the screen, e.g. to move between fields.
            if let (Key::Up | Key::Down, Some(f)) = (k, &self.on_arrow) {
                f(cx, *k);
                cx.stop();
                return;
            }
            if !matches!(k, Key::Up | Key::Down) {
                cx.stop();
            }
        }
        let (caret, anchor) = self.caret(cx.state.get::<Caret>());
        let spot = Spot {
            pos: caret,
            lead: cx.state.get::<Caret>().lead,
        };
        let sel = caret.min(anchor)..caret.max(anchor);
        let bounds = self.boundaries();
        let prev = bounds.iter().rfind(|&&b| b < caret).copied();
        let next = bounds.iter().find(|&&b| b > caret).copied();
        let place = |cx: &mut EventCx, to: Spot, anchor: usize| {
            let c = cx.state.get::<Caret>();
            (c.pos, c.lead, c.anchor) = (to.pos, to.lead, anchor);
            // Restart the blink, solid first, so the caret shows while typing.
            c.blink = None;
            cx.request_redraw();
        };
        let select = |cx: &mut EventCx, pos: usize, anchor: usize| {
            place(cx, Spot { pos, lead: false }, anchor);
        };
        // Replaces `range` (chars) with `with` and puts the caret after it.
        let replace = |cx: &mut EventCx, range: Range<usize>, with: &str| {
            let mut v = self.value.clone();
            v.replace_range(self.byte(range.start)..self.byte(range.end), with);
            if self.accept.as_ref().is_some_and(|ok| !ok(&self.value, &v)) {
                return;
            }
            let at = range.start + with.chars().count();
            select(cx, at, at);
            cx.state.get::<Caret>().seen = v.clone();
            if let Some(f) = &self.on_change {
                f(cx, v);
            }
        };
        if let (Event::PointerMove { x, y }, Some((px, py, _))) =
            (ev, cx.state.get::<Caret>().press)
            && (x - px).hypot(y - py) > SLOP
        {
            cx.state.get::<Caret>().press = None;
        }
        let editable = self.on_change.is_some();
        match ev {
            Event::Compose(t) => {
                cx.state.get::<Caret>().compose = t.clone();
                cx.state.get::<Caret>().blink = None;
                cx.request_redraw();
            }
            Event::PointerDown { x, y } if cx.hit(*x, *y) => {
                let at = self.spot_at(cx.text, cx.rect, spot, *x);
                let keep = if cx.shift { anchor } else { at.pos };
                place(cx, at, keep);
                cx.state.get::<Caret>().dragging = true;
                cx.focus(self.keyboard);
                if editable && !cx.mouse {
                    cx.state.get::<Caret>().press = Some((*x, *y, cx.now));
                    cx.wake_at(cx.now + LONG_PRESS);
                }
            }
            // A finger held still selects the word under it and opens the edit menu.
            Event::Timer => {
                let c = cx.state.get::<Caret>();
                let Some((x, y, _)) = c.press.filter(|p| cx.now >= p.2 + LONG_PRESS) else {
                    return;
                };
                (c.press, c.dragging) = (None, false);
                let at = self.spot_at(cx.text, cx.rect, spot, x);
                let w = match self.is_password() {
                    true => 0..*bounds.last().unwrap(),
                    false => self.word_at(at.pos),
                };
                select(cx, w.end, w.start);
                cx.edit_menu((x, y), self.edits(&w));
            }
            Event::ContextMenu { x, y } if editable && cx.hit(*x, *y) => {
                let at = self.spot_at(cx.text, cx.rect, spot, *x);
                // A click on the selection keeps it, to cut or copy.
                let sel = if sel.contains(&at.pos) || (!sel.is_empty() && at.pos == sel.end) {
                    sel
                } else {
                    place(cx, at, at.pos);
                    at.pos..at.pos
                };
                cx.focus(self.keyboard);
                cx.edit_menu((*x, *y), self.edits(&sel));
            }
            Event::PointerMove { x, .. } if cx.state.get::<Caret>().dragging => {
                let at = self.spot_at(cx.text, cx.rect, spot, *x);
                if at.pos != caret {
                    place(cx, at, anchor);
                }
            }
            Event::PointerUp { .. } | Event::Cancel => {
                let c = cx.state.get::<Caret>();
                (c.dragging, c.press) = (false, None);
            }
            Event::Text(t) => {
                cx.state.get::<Caret>().compose.clear();
                replace(cx, sel, t)
            }
            Event::Key(Key::Backspace | Key::Delete | Key::DeleteBefore(_)) if !sel.is_empty() => {
                replace(cx, sel, "")
            }
            Event::Key(Key::DeleteBefore(units)) => {
                let (mut left, mut from) = (*units, caret);
                for &b in bounds.iter().rev().filter(|&&b| b < caret) {
                    if left == 0 {
                        break;
                    }
                    let gone = self.value[self.byte(b)..self.byte(from)].encode_utf16();
                    left = left.saturating_sub(gone.count());
                    from = b;
                }
                if from < caret {
                    replace(cx, from..caret, "");
                }
            }
            Event::Key(Key::Backspace) if let Some(p) = prev => replace(cx, p..caret, ""),
            Event::Key(Key::Delete) if let Some(n) = next => replace(cx, caret..n, ""),
            Event::Key(k @ (Key::Left | Key::Right | Key::Home | Key::End)) => {
                let collapse = !cx.shift && !sel.is_empty();
                let end = |pos| Spot { pos, lead: false };
                let to = match k {
                    Key::Home => end(0),
                    Key::End => end(*bounds.last().unwrap()),
                    _ => {
                        let line = self.line(cx.text, &self.shown());
                        let right = *k == Key::Right;
                        match collapse {
                            true => line.side(&sel, right),
                            false => line.step(spot, right),
                        }
                    }
                };
                place(cx, to, if cx.shift { anchor } else { to.pos });
            }
            Event::Key(Key::Enter) => {
                if let Some(f) = &self.on_submit {
                    f(cx);
                }
            }
            Event::Blur => {
                cx.state.get::<Caret>().compose.clear();
                if let Some(f) = &self.on_blur {
                    f(cx);
                }
            }
            Event::Key(Key::SelectAll) => select(cx, *bounds.last().unwrap(), 0),
            Event::Key(k @ (Key::Copy | Key::Cut)) if !sel.is_empty() && !self.is_password() => {
                cx.copy(&self.value[self.byte(sel.start)..self.byte(sel.end)]);
                if *k == Key::Cut {
                    replace(cx, sel, "");
                }
            }
            _ => {}
        }
    }
}
