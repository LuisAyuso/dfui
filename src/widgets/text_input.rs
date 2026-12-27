use crate::theme::{Rounding, TextSize};
use std::borrow::Cow;
use std::ops::{Range, RangeInclusive};
use std::time::Duration;

use taffy::util::ResolveOrZero;
use taffy::{AvailableSpace, LengthPercentage, LengthPercentageAuto, Size, Style};
use unicode_segmentation::UnicodeSegmentation;
use web_time::Instant;

use super::Styled;
use super::scroll::{ScrollState, drag_scroll};
use super::scrollbar::{Bar, Edge, Scrollbar, Span};
use crate::caret::{Rows, Spot};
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
    /// The bytes of `compose` it is working on, the caret after them; `None`
    /// hides the caret.
    clause: Option<Range<usize>>,
    /// How far a field of several lines is scrolled, and whether the next
    /// paint scrolls it to the caret.
    scroll: ScrollState,
    bar: Bar,
    /// Where a finger came down in a field that scrolls: the caret goes there
    /// once it lifts, unless it scrolled.
    tap: Option<(f32, f32)>,
    reveal: bool,
    /// The x that Up and Down keep to.
    column: Option<f32>,
    /// A press that becomes a long press if held still: where and when.
    press: Option<(f32, f32, Instant)>,
}

/// Width of a selected line break.
const BREAK: f32 = 5.0;
const BLINK: Duration = Duration::from_millis(500);

/// Whether an edit from the first value to the second may happen.
type Accept = Box<dyn Fn(&str, &str) -> bool>;

/// Controlled text field: shows `value`, reports edits via `on_change`.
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
    lines: Option<RangeInclusive<usize>>,
    bar: Scrollbar,
    style: Style,
}

/// Editable text showing `value`; edits arrive in `on_change`. A single line
/// unless it has [`lines`](TextInput::lines).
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
        lines: None,
        bar: Scrollbar::default(),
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
    /// Called on Enter while the field is focused. In a field of several
    /// [`lines`](Self::lines), Shift+Enter then starts a new one.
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
    /// Wraps and takes line breaks: at least `lines.start()` lines tall,
    /// growing with the text to `lines.end()` and scrolling past that, e.g.
    /// `3..=8`. Enter starts a new line. Passwords stay on one line.
    pub fn lines(mut self, lines: RangeInclusive<usize>) -> Self {
        self.lines = Some(lines);
        self
    }
    /// When the scrollbar of a field of several [`lines`](Self::lines)
    /// shows; [`Scrollbar::Auto`] by default.
    pub fn scrollbar(mut self, show: Scrollbar) -> Self {
        self.bar = show;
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

    /// The lines of a field that wraps, fewest and most.
    fn wraps(&self) -> Option<(usize, usize)> {
        let l = self.lines.as_ref().filter(|_| !self.is_password())?;
        let least = (*l.start()).max(1);
        Some((least, (*l.end()).max(least)))
    }

    fn soft_keyboard(&self) -> Keyboard {
        match self.wraps() {
            Some(_) => Keyboard::Multiline,
            None => self.keyboard,
        }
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

    /// The style, with room for a scrollbar that stays.
    fn padded(&self) -> Style {
        let mut s = self.style.clone();
        let gutter = self.wraps().map_or(0.0, |_| self.bar.gutter());
        if gutter > 0.0 {
            let p = s.padding.right.resolve_or_zero(None, |_, _| 0.0);
            s.padding.right = LengthPercentage::length(p + gutter);
        }
        s
    }

    fn content(&self, text: &Text, r: Rect) -> Rect {
        let p = self.padded().padding;
        let res = |l: LengthPercentage| l.resolve_or_zero(Some(r.w), |_, _| 0.0);
        let (l, t) = (res(p.left), res(p.top));
        let c = Rect::new(
            r.x + l,
            r.y + t,
            r.w - l - res(p.right),
            r.h - t - res(p.bottom),
        );
        // Layout turned the padding around too.
        text.mirror(r, c)
    }

    /// `shown` in rows for a content box `width` wide.
    fn rows(&self, text: &Text, shown: &str, width: f32) -> Rows {
        // Paint's box is snapped to whole px, so measuring rounds down too.
        // Leaves room for the caret.
        let max = self.wraps().map(|_| (width.floor() - 2.0).max(1.0));
        Rows::new(text, shown, self.font, text.px(self.size), max)
    }

    /// The scrollbar's place, inside the border of a field at `r`.
    fn edge(&self, r: Rect, rtl: bool, offset: f32, max: f32, view: f32) -> Edge {
        Edge {
            rect: Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0),
            horizontal: false,
            rtl,
            show: self.bar,
            span: Span { offset, max, view },
        }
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

    /// The stored caret and anchor; in a value this field didn't write, where
    /// [`carried`] puts them.
    fn caret(&self, c: &mut Caret) -> (usize, usize) {
        let bounds = self.boundaries();
        if c.seen != self.value {
            let to = |i| carried(&c.seen, &self.value, i);
            (c.pos, c.anchor) = (to(c.pos), to(c.anchor));
            c.seen = self.value.clone();
            (c.lead, c.reveal, c.column) = (false, true, None);
        }
        let snap = |i: usize| bounds.iter().copied().rfind(|&b| b <= i).unwrap_or(0);
        (c.pos, c.anchor) = (snap(c.pos), snap(c.anchor));
        (c.pos, c.anchor)
    }

    /// Spot nearest to (`x`, `y`), with the field laid out for a caret at
    /// `spot` and scrolled by `scroll`.
    fn spot_at(&self, text: &Text, r: Rect, spot: Spot, scroll: f32, (x, y): (f32, f32)) -> Spot {
        let c = self.content(text, r);
        let rows = self.rows(text, &self.shown(), c.w);
        let h = text.line_height(self.font, self.size);
        // A single row takes any height.
        let i = ((y - c.y + scroll) / h).max(0.0) as usize;
        rows.at(text, i.min(rows.len() - 1), x - c.x, spot, c.w)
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

/// How far `rows` rows of height `h` scroll in a box `height` tall. Boxes are
/// snapped to whole px, so less than one is no overflow.
fn scroll_max(rows: usize, h: f32, height: f32) -> f32 {
    let over = rows as f32 * h - height;
    if over < 1.0 { 0.0 } else { over }
}

/// Where the caret at char `at` of `old` goes in `new`, e.g. when the app
/// formats what is typed: it stays with the text around it, or at the end.
fn carried(old: &str, new: &str, at: usize) -> usize {
    let (n, m) = (old.chars().count(), new.chars().count());
    let same = old.chars().zip(new.chars()).take_while(|(a, b)| a == b);
    let same = same.count();
    let tail = old.chars().rev().zip(new.chars().rev());
    let tail = tail.take_while(|(a, b)| a == b).count();
    let recased = n == m && old.to_lowercase() == new.to_lowercase();
    // Nothing in common: another text altogether.
    if at >= n || (same + tail == 0 && !recased) {
        m
    } else if recased || at <= same {
        at
    } else if at >= n - tail {
        (m + at).saturating_sub(n)
    } else {
        m
    }
}

#[cfg(test)]
#[test]
fn a_caret_is_carried_with_the_text_around_it() {
    assert_eq!(carried("abxc", "ABXC", 3), 3);
    assert_eq!(carried("1,2534", "12,534", 4), 4, "thousands regrouped");
    assert_eq!(carried("ab c", "abc", 1), 1);
    assert_eq!(
        carried("abc", "abc more", 3),
        8,
        "at the end it stays there"
    );
    assert_eq!(carried("abc", "hello", 0), 5);
    assert_eq!(carried("aa", "a", 1), 1);
    assert_eq!(carried("abc", "", 2), 0);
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
        let keyboard = Some(self.soft_keyboard());
        self.on_change.is_some().then_some(Focus {
            radius: Rounding::Medium,
            keyboard,
        })
    }
    fn style(&self) -> Style {
        self.padded()
    }
    fn measure_key(&self) -> u64 {
        let text = self.wraps().map(|w| (w, &self.value));
        crate::idmap::hash((self.font, self.size, text))
    }
    fn measure(
        &self,
        known: Size<Option<f32>>,
        _available: Size<AvailableSpace>,
        text: &Text,
    ) -> Size<f32> {
        let width = known.width.unwrap_or(160.0);
        let height = known.height.unwrap_or_else(|| {
            let lines = self.wraps().map_or(1, |(least, most)| {
                self.rows(text, &self.value, width).len().clamp(least, most)
            });
            lines as f32 * text.line_height(self.font, self.size)
        });
        Size { width, height }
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

        let c = self.content(cx.text, r);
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
            let clause = cx.state.get::<Caret>().clause.clone();
            let chars = |b: usize| {
                let whole = compose
                    .char_indices()
                    .take_while(|&(at, c)| at + c.len_utf8() <= b);
                a + whole.count()
            };
            let all = a..chars(compose.len());
            let part = clause.map(|c| chars(c.start)..chars(c.end));
            spot = Spot {
                pos: part.as_ref().map_or(all.end, |p| p.end),
                lead: false,
            };
            (all, part)
        });
        cx.state.get::<Caret>().compose = compose;
        let rows = self.rows(cx.text, &shown, c.w);
        let h = cx.text.line_height(self.font, self.size);
        let caret_row = rows.row_of(spot);
        let multi = self.wraps().is_some();
        let top = if multi {
            let st = cx.state.get::<Caret>();
            let sc = &mut st.scroll;
            sc.max = scroll_max(rows.len(), h, c.h);
            sc.advance(cx.now);
            let before = sc.offset;
            if std::mem::take(&mut st.reveal) {
                let at = caret_row as f32 * h;
                sc.offset = sc.offset.max(at + h - c.h).min(at);
                if sc.offset != before {
                    sc.drag.stop();
                    (sc.bounce, sc.over) = (None, 0.0);
                }
            }
            sc.offset = sc.offset.clamp(0.0, sc.max);
            let moving = sc.moving();
            if moving || sc.offset != before {
                st.bar.touch(cx.now);
            }
            let shown = sc.shown();
            if moving {
                cx.request_frame();
            }
            c.y - shown
        } else {
            c.y + ((c.h - h) / 2.0).max(0.0)
        };
        let sel = caret.min(anchor)..caret.max(anchor);
        cx.with_clip(c, |cx| {
            if shown.is_empty() {
                let muted = cx.theme.muted;
                let max = multi.then_some(c.w);
                let w = cx
                    .measure(&self.placeholder, self.font, self.size, max)
                    .width;
                let x = match cx.direction().is_rtl() {
                    true => c.x + c.w - w,
                    false => c.x,
                };
                cx.text(
                    &self.placeholder,
                    self.font,
                    self.size,
                    muted,
                    max,
                    (x, top),
                );
            }
            for i in 0..rows.len() {
                let y = top + i as f32 * h;
                if multi && (y + h <= c.y || y >= c.y + c.h) {
                    continue;
                }
                let line = rows.line(cx.text, i);
                let x = c.x - rows.shift(&line, spot, c.w);
                if let Some((all, part)) = &composing {
                    for (a, b) in line.spans(all) {
                        let under = Rect::new(x + a, y + h - 2.0, b - a, 1.5);
                        cx.fill(under, 0.0, color);
                    }
                    for (a, b) in part.iter().flat_map(|p| line.spans(p)) {
                        cx.fill(Rect::new(x + a, y, b - a, h), 0.0, accent.alpha(0.15));
                    }
                } else if cx.focused && !sel.is_empty() {
                    for (a, b) in line.spans(&sel) {
                        let span = Rect::new(x + a, y, b - a, h);
                        cx.fill(span, 0.0, accent.alpha(0.25));
                    }
                    // A selected line break shows, or an empty line wouldn't.
                    if rows.takes_break(i, &sel) {
                        let end = rows.x(cx.text, rows.end(i), c.w);
                        let end = match rows.reads_rtl(i) {
                            true => end - BREAK,
                            false => end,
                        };
                        cx.fill(Rect::new(c.x + end, y, BREAK, h), 0.0, accent.alpha(0.25));
                    }
                }
                cx.text(rows.text(i), self.font, self.size, color, None, (x, y));
            }
            if cx.focused {
                let now = cx.now;
                let start = *cx.state.get::<Caret>().blink.get_or_insert(now);
                let phase = now.saturating_duration_since(start).as_millis() / BLINK.as_millis();
                let x = c.x + rows.x(cx.text, spot, c.w);
                let bar = Rect::new(x, top + caret_row as f32 * h, 1.5, h);
                cx.ime_area(bar);
                let hidden = matches!(&composing, Some((_, None)));
                if phase.is_multiple_of(2) && !hidden {
                    cx.fill(bar, 0.0, accent);
                }
                cx.request_frame_at(start + BLINK * (phase as u32 + 1));
            }
        });
        if multi {
            let st = cx.state.get::<Caret>();
            let mut bar = std::mem::take(&mut st.bar);
            let (offset, max) = (st.scroll.offset, st.scroll.max);
            let e = self.edge(r, cx.direction().is_rtl(), offset, max, c.h);
            bar.paint(cx, &e);
            cx.state.get::<Caret>().bar = bar;
        }
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let multi = self.wraps().is_some();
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
            // Commands too, e.g. saving while typing.
            if matches!(k, Key::Command(_)) {
                return;
            }
            if multi || !matches!(k, Key::Up | Key::Down) {
                cx.stop();
            }
        }
        let (caret, anchor) = self.caret(cx.state.get::<Caret>());
        let spot = Spot {
            pos: caret,
            lead: cx.state.get::<Caret>().lead,
        };
        let scroll = cx.state.get::<Caret>().scroll.offset;
        let sel = caret.min(anchor)..caret.max(anchor);
        let bounds = self.boundaries();
        let prev = bounds.iter().rfind(|&&b| b < caret).copied();
        let next = bounds.iter().find(|&&b| b > caret).copied();
        let place = |cx: &mut EventCx, to: Spot, anchor: usize| {
            let c = cx.state.get::<Caret>();
            (c.pos, c.lead, c.anchor) = (to.pos, to.lead, anchor);
            (c.reveal, c.column) = (true, None);
            // Restart the blink, solid first, so the caret shows while typing.
            c.blink = None;
            cx.request_redraw();
        };
        let select = |cx: &mut EventCx, pos: usize, anchor: usize| {
            place(cx, Spot { pos, lead: false }, anchor);
        };
        // Replaces `range` (chars) with `with` and puts the caret after it.
        let replace = |cx: &mut EventCx, range: Range<usize>, typed: &str| {
            let with: String = match multi {
                true => typed.replace("\r\n", "\n"),
                false => typed
                    .chars()
                    .filter(|c| !matches!(c, '\r' | '\n'))
                    .collect(),
            };
            // Return on a soft keyboard, in a field of one line.
            if with.is_empty() && !typed.is_empty() {
                return;
            }
            let mut v = self.value.clone();
            v.replace_range(self.byte(range.start)..self.byte(range.end), &with);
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
        // Whether a finger scrolls it.
        let mut scrolls = false;
        let pointer = matches!(
            ev,
            Event::PointerMove { .. }
                | Event::PointerDown { .. }
                | Event::PointerUp { .. }
                | Event::Cancel
                | Event::Leave
                | Event::Wheel { .. }
        );
        if multi && pointer {
            let c = self.content(cx.text, cx.rect);
            let rows = self.rows(cx.text, &self.shown(), c.w).len();
            let max = scroll_max(rows, cx.text.line_height(self.font, self.size), c.h);
            let e = self.edge(cx.rect, cx.direction().is_rtl(), scroll, max, c.h);
            let mut bar = std::mem::take(&mut cx.state.get::<Caret>().bar);
            let to = bar.event(ev, cx, &e);
            let st = cx.state.get::<Caret>();
            st.bar = bar;
            if let Some(to) = to {
                st.scroll.offset = to;
                st.scroll.drag.stop();
                return;
            }
            scrolls = max > 0.0 && !cx.mouse;
            // At its end the page around it goes on.
            let wheel = matches!(ev, Event::Wheel { dy, .. }
                if (scroll + dy).clamp(0.0, max) != scroll);
            let finger = scrolls && !matches!(ev, Event::Wheel { .. });
            if wheel || finger || matches!(ev, Event::Cancel) {
                drag_scroll(ev, cx, false, (max, c.h), |st| {
                    &mut st.get::<Caret>().scroll
                });
            }
            if wheel {
                cx.state.get::<Caret>().bar.touch(cx.now);
            }
            if cx.capture {
                let c = cx.state.get::<Caret>();
                (c.tap, c.press) = (None, None);
                return;
            }
        }
        let editable = self.on_change.is_some();
        match ev {
            Event::Compose(t) => {
                let c = cx.state.get::<Caret>();
                (c.compose, c.clause) = (t.clone(), Some(t.len()..t.len()));
                (c.blink, c.reveal) = (None, true);
                cx.request_redraw();
            }
            Event::ComposeCaret(at) => {
                let c = cx.state.get::<Caret>();
                (c.clause, c.blink, c.reveal) = (at.clone(), None, true);
                cx.request_redraw();
            }
            Event::PointerDown { x, y } if scrolls && cx.hit(*x, *y) => {
                let c = cx.state.get::<Caret>();
                c.tap = Some((*x, *y));
                if cx.focused {
                    cx.focus(self.soft_keyboard());
                }
                if editable {
                    cx.state.get::<Caret>().press = Some((*x, *y, cx.now));
                    cx.wake_at(cx.now + LONG_PRESS);
                }
            }
            Event::PointerDown { x, y } if cx.hit(*x, *y) => {
                let at = self.spot_at(cx.text, cx.rect, spot, scroll, (*x, *y));
                let keep = if cx.shift { anchor } else { at.pos };
                place(cx, at, keep);
                cx.state.get::<Caret>().dragging = true;
                cx.focus(self.soft_keyboard());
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
                (c.press, c.tap, c.dragging) = (None, None, false);
                let at = self.spot_at(cx.text, cx.rect, spot, scroll, (x, y));
                let w = match self.is_password() {
                    true => 0..*bounds.last().unwrap(),
                    false => self.word_at(at.pos),
                };
                select(cx, w.end, w.start);
                cx.focus(self.soft_keyboard());
                cx.edit_menu((x, y), self.edits(&w));
            }
            Event::ContextMenu { x, y } if editable && cx.hit(*x, *y) => {
                let at = self.spot_at(cx.text, cx.rect, spot, scroll, (*x, *y));
                // A click on the selection keeps it, to cut or copy.
                let sel = if sel.contains(&at.pos) || (!sel.is_empty() && at.pos == sel.end) {
                    sel
                } else {
                    place(cx, at, at.pos);
                    at.pos..at.pos
                };
                cx.focus(self.soft_keyboard());
                cx.edit_menu((*x, *y), self.edits(&sel));
            }
            Event::PointerMove { x, y } if cx.state.get::<Caret>().dragging => {
                let at = self.spot_at(cx.text, cx.rect, spot, scroll, (*x, *y));
                if at != spot {
                    place(cx, at, anchor);
                }
            }
            Event::PointerUp { .. } | Event::Cancel => {
                let c = cx.state.get::<Caret>();
                (c.dragging, c.press) = (false, None);
                let tap = c.tap.take();
                if let Some(at) = tap.filter(|_| !matches!(ev, Event::Cancel)) {
                    let at = self.spot_at(cx.text, cx.rect, spot, scroll, at);
                    place(cx, at, if cx.shift { anchor } else { at.pos });
                    cx.focus(self.soft_keyboard());
                }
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
                let rows = self.rows(cx.text, &self.shown(), self.content(cx.text, cx.rect).w);
                let right = *k == Key::Right;
                let to = match k {
                    Key::Home | Key::End => rows.row_edge(cx.text, spot, *k == Key::End),
                    _ if !cx.shift && !sel.is_empty() => rows.side(cx.text, &sel, right),
                    _ => rows.step(cx.text, spot, right),
                };
                place(cx, to, if cx.shift { anchor } else { to.pos });
            }
            Event::Key(k @ (Key::Up | Key::Down | Key::PageUp | Key::PageDown)) if multi => {
                let c = self.content(cx.text, cx.rect);
                let rows = self.rows(cx.text, &self.shown(), c.w);
                let column = cx.state.get::<Caret>().column;
                let x = column.unwrap_or_else(|| rows.x(cx.text, spot, c.w));
                let page = (c.h / cx.text.line_height(self.font, self.size)).max(1.0) as isize;
                let by = match k {
                    Key::Up => -1,
                    Key::Down => 1,
                    Key::PageUp => -page,
                    _ => page,
                };
                let to = rows.rows_from(cx.text, spot, by, x, c.w);
                place(cx, to, if cx.shift { anchor } else { to.pos });
                cx.state.get::<Caret>().column = Some(x);
            }
            Event::Key(Key::Enter) if multi && (cx.shift || self.on_submit.is_none()) => {
                replace(cx, sel, "\n")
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
