use crate::theme::TextSize;
use crate::tokens;
use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use taffy::{AvailableSpace, Size, Style};

use super::Styled;
use crate::anim::{Animated, Lerp, Morph, ease};
use crate::render::Color;
use crate::text::{Font, Text};
use crate::theme::Ink;
use crate::widget::{BuildCx, Element, PaintCx, Widget};

/// How far toward bold an ancestor wants its labels, 0..=1, whether to dim
/// them, their default color, and whether a pressed one centers in its box;
/// a button sets the first two before its children paint.
#[derive(Clone, Default)]
pub(crate) struct Emphasis(pub Rc<Cell<f32>>, pub Rc<Cell<bool>>, pub Ink, pub bool);

#[derive(Default)]
struct LabelState {
    emphasis: Option<Emphasis>,
    /// Toward bold for [`Label::emphasized`].
    bold: Animated<f32>,
    /// `emphasized` at the last paint.
    on: bool,
}

/// How long [`Label::emphasized`] takes to morph.
const MORPH: Duration = tokens::motion::MEDIUM;

/// In a row short of space, words longer than this break rather than push
/// the rest out, in font sizes.
const LEAST: f32 = 10.0;

/// A run of text built by [`text`]; see there.
pub struct Label {
    text: String,
    /// What it says instead where the interface reads right to left.
    turned: Option<&'static str>,
    font: Font,
    size: TextSize,
    color: Ink,
    max_lines: Option<usize>,
    emphasized: bool,
    center: bool,
    style: Style,
}

/// A run of text, wrapped at spaces to the available width, and inside words
/// longer than that, e.g. a URL. [`Label::max_lines`] holds it to a few lines
/// (one for a table cell), ending in "…". In a `row` that
/// runs short of space, labels shrink and wrap like any flex item, down to
/// their longest word: to keep a short one like "5 min" whole beside a long
/// name, give it `.shrink(0.0)` and the name `.max_lines(1)`, which cuts it
/// with "…" and lets it give way.
#[doc = example!("text")]
pub fn text(s: impl Into<String>) -> Label {
    Label {
        text: s.into(),
        turned: None,
        font: Font::DEFAULT,
        size: TextSize::Body,
        color: Ink::Content,
        max_lines: None,
        emphasized: false,
        center: false,
        style: Style::default(),
    }
}

impl Label {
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
    /// Text color; by default the content color of the enclosing container or button.
    pub fn color(mut self, c: impl Into<Ink>) -> Self {
        self.color = c.into();
        self
    }
    /// Morphs the glyphs to bold while `on`, e.g. for the focused item. Takes
    /// a one-line label in [`Font::DEFAULT`] or [`Font::ITALIC`]; one that
    /// wraps switches font halfway.
    pub fn emphasized(mut self, on: bool) -> Self {
        self.emphasized = on;
        self
    }
    /// Keeps a one-line label centered on its box while [`Label::emphasized`]
    /// widens it, e.g. in a centered tab; by default it keeps its start.
    pub fn center(mut self) -> Self {
        self.center = true;
        self
    }
    /// At most `n` lines; cut text ends in "…".
    pub fn max_lines(mut self, n: usize) -> Self {
        self.max_lines = Some(n.max(1));
        self
    }

    /// Shows `s` instead where the interface reads right to left, for an
    /// arrow character, which text doesn't mirror.
    pub(crate) fn turned(mut self, s: &'static str) -> Self {
        self.turned = Some(s);
        self
    }

    fn source(&self, text: &Text) -> &str {
        let turned = self.turned.filter(|_| text.direction().is_rtl());
        turned.unwrap_or(&self.text)
    }

    fn shown<'a>(&'a self, text: &Text, font: Font, max_width: Option<f32>) -> Cow<'a, str> {
        match (self.max_lines, max_width) {
            (Some(n), Some(w)) => text.truncate(self.source(text), font, self.size, w, n),
            _ => Cow::Borrowed(self.source(text)),
        }
    }
}

impl From<Label> for Element {
    fn from(w: Label) -> Self {
        Element::new(w)
    }
}

impl Styled for Label {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Label {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure(
        &self,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
        text: &Text,
    ) -> Size<f32> {
        let max = known.width.or(match available.width {
            AvailableSpace::Definite(w) => Some(w),
            AvailableSpace::MinContent => Some(0.0),
            AvailableSpace::MaxContent => None,
        });
        // Paint wraps at its snapped width plus 1px of slack, and snapping can
        // round the width down: measure at the narrowest it can paint at.
        let max = max.map(|w| w.floor() + 1.0);
        let mut l = text.layout(&self.shown(text, self.font, max), self.font, self.size, max);
        let least = LEAST * text.px(self.size);
        if available.width == AvailableSpace::MinContent && known.width.is_none() && l.width > least
        {
            let shown = self.shown(text, self.font, Some(least));
            l = text.layout(&shown, self.font, self.size, Some(least));
        }
        Size {
            width: known.width.unwrap_or(l.width),
            height: known.height.unwrap_or(l.height),
        }
    }
    fn measure_key(&self) -> u64 {
        crate::idmap::hash((&self.text, self.font, self.size, self.max_lines))
    }
    fn expand(&self, cx: &mut BuildCx) {
        cx.state.get::<LabelState>().emphasis = cx.scope.get::<Emphasis>().cloned();
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (r, s, now) = (cx.rect, self.size, cx.now);
        let st = cx.state.get::<LabelState>();
        let (pressed, dim, content, centered) = st
            .emphasis
            .as_ref()
            .map_or((0.0, false, Ink::Content, false), |e| {
                (e.0.get(), e.1.get(), e.2, e.3)
            });
        // Emphasized by the tap that pressed it (a row that opens, a header
        // that sorts): carry on from the press's weight, so it doesn't dip
        // back to regular between the two.
        if self.emphasized && !st.on && pressed > st.bold.get(now) {
            st.bold = Animated::default();
            st.bold.to(pressed, now, MORPH, ease::out_cubic);
        }
        st.on = self.emphasized;
        let target = if self.emphasized { 1.0 } else { 0.0 };
        st.bold.to(target, now, MORPH, ease::out_cubic);
        let (own, moving) = (st.bold.get(now), st.bold.running(now));
        if moving {
            cx.request_frame();
        }
        let t = pressed.max(own);
        let ink = if self.color == Ink::Content {
            content
        } else {
            self.color
        };
        let c = cx.color(ink);
        let c = if dim { c.alpha(c.a * 0.5) } else { c };
        let max = Some(r.w + 1.0);
        let bold = self.font.bolder().filter(|_| t > 0.0);
        // Bold could break its lines elsewhere, so a press leaves it be.
        let wraps = bold.is_some() && {
            let lh = cx.text.line_height(self.font, s);
            cx.text
                .layout(self.source(cx.text), self.font, s, max)
                .height
                > 1.5 * lh
        };
        let bold = bold.filter(|_| !wraps || own > 0.0);
        // A button centers its label; a list item's and an emphasized one keep
        // their start.
        let center = self.center || pressed > 0.0 && centered;
        if let (Some(b), false) = (bold, wraps) {
            let fits = match self.max_lines {
                None => true,
                Some(_) => cx.text.layout(self.source(cx.text), b, s, None).width <= r.w + 1.0,
            };
            if fits {
                let fonts = (self.font, b);
                let source = self.source(cx.text).to_owned();
                return weight(cx, &source, fonts, s, c, t, (r.x, r.w), r.y, center);
            }
        }
        let font = bold.filter(|_| t >= 0.5).unwrap_or(self.font);
        let shown = self.shown(cx.text, font, max);
        let x = match cx.direction().is_rtl() {
            true => r.x + (r.w - cx.text.layout(&shown, font, s, max).width).max(0.0),
            false => r.x,
        };
        cx.text(&shown, font, s, c, max, (x, r.y));
    }
}

/// One line of `s` between the first font (`t` 0) and the second (`t` 1) in `x..x + w`,
/// centered or from `x`, with its top at `y`. Between the two, each glyph's
/// outline morphs and the glyphs slide between the two spacings.
#[allow(clippy::too_many_arguments)]
pub(crate) fn weight(
    cx: &mut PaintCx,
    s: &str,
    (regular, bold): (Font, Font),
    size: TextSize,
    color: Color,
    t: f32,
    (x, w): (f32, f32),
    y: f32,
    center: bool,
) {
    let rtl = cx.direction().is_rtl();
    let start = |lw: f32| match (center, rtl) {
        (true, _) => x + (w - lw) / 2.0,
        (false, true) => x + w - lw,
        (false, false) => x,
    };
    // ponytail: joined letters don't morph one by one, so such text switches
    // font halfway; morph its shaped glyphs if that shows.
    let joined = crate::text::has_rtl(s);
    if t <= 0.0 || t >= 1.0 || joined {
        let font = if t >= if joined { 0.5 } else { 1.0 } {
            bold
        } else {
            regular
        };
        let lw = cx.text.layout(s, font, size, None).width;
        cx.text(s, font, size, color, None, (start(lw), y));
        return;
    }
    let px = cx.px(size);
    let a = cx.text.caret_stops(s, regular, px);
    let b = cx.text.caret_stops(s, bold, px);
    let lw = a[a.len() - 1].lerp(b[b.len() - 1], t);
    let (x0, base) = (start(lw), y + cx.text.ascent(regular, size));
    for (i, ch) in s.chars().enumerate() {
        let from = cx.glyph_path(regular, ch, px);
        let to = cx.glyph_path(bold, ch, px);
        if let (Some(p), Some(q)) = (from, to) {
            let glyph = Morph::new(&p, &q)
                .at(t)
                .offset(x0 + a[i].lerp(b[i], t), base);
            cx.path(&glyph, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_no_fewer_lines_than_any_snapped_width_paints() {
        let t = Text::default();
        let s = "mögliche Flugbahnen. Hat der";
        let l = text(s);
        let line = t.layout(s, Font::DEFAULT, l.size, None).width;
        for i in 0..=40 {
            let w = line - 1.5 + i as f32 * 0.05;
            let known = Size {
                width: Some(w),
                height: None,
            };
            let measured = l
                .measure(
                    known,
                    Size {
                        width: AvailableSpace::MaxContent,
                        height: AvailableSpace::MaxContent,
                    },
                    &t,
                )
                .height;
            let painted = t
                .layout(s, Font::DEFAULT, l.size, Some(w.floor() + 1.0))
                .height;
            assert!(
                measured >= painted,
                "at {w}: measured {measured}, painted {painted}"
            );
        }
    }
}
