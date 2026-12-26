use crate::theme::TextSize;
use crate::tokens;
use std::f32::consts::{PI, TAU};
use std::time::Duration;

use taffy::{AvailableSpace, Size, Style};
use web_time::Instant;

use super::Styled;
use crate::anim::{Animated, Lerp, Morph, ease};
use crate::path::{Path, Point, Quad};
use crate::render::{Color, Rect};
use crate::text::{Font, Text};
use crate::theme::{Ink, Role};
use crate::widget::{Element, PaintCx, Widget};

/// How long a determinate bar eases to a new value.
const STEP: Duration = tokens::motion::LONG;
/// One sweep of the wait bar.
const SWEEP: f32 = 1.6;
/// Seconds the spinner takes from one shape to the next.
const LEG: f32 = 0.8;

#[derive(Default)]
struct ProgressState {
    start: Option<Instant>,
    shown: Vec<Animated<f32>>,
}

/// A horizontal bar: one or more fractions filled over a track, or, with
/// none, a segment sweeping across while the length of a wait is unknown.
pub struct Progress {
    /// Fractions in 0..=1, each with its color.
    layers: Vec<(f32, Ink)>,
    accent: Ink,
    track: Ink,
    ease: Duration,
    style: Style,
}

/// A bar filled to `value` in 0..=1; changes ease in.
#[doc = example!("progress")]
pub fn progress(value: f32) -> Progress {
    let mut p = wait_bar();
    p.layers.push((value, Role::Accent.into()));
    p
}

/// Several fractions in one bar, e.g. played over buffered, or tasks running
/// at different speeds. Smaller values are drawn on top, so each shows.
pub fn stacked_progress(layers: impl IntoIterator<Item = (f32, Color)>) -> Progress {
    Progress {
        layers: layers.into_iter().map(|(v, c)| (v, c.into())).collect(),
        accent: Role::Accent.into(),
        track: Role::Track.into(),
        ease: STEP,
        style: Style::default(),
    }
}

/// A bar for a wait of unknown length: a segment sweeps across, looping.
pub fn wait_bar() -> Progress {
    stacked_progress([])
}

impl Progress {
    /// Color of a single-value bar or the wait bar's segment.
    pub fn accent(mut self, c: impl Into<Ink>) -> Self {
        let c = c.into();
        self.accent = c;
        if let [(_, color)] = self.layers.as_mut_slice() {
            *color = c;
        }
        self
    }
    /// Color of the unfilled bar; [`Role::Track`] by default.
    pub fn track(mut self, c: impl Into<Ink>) -> Self {
        self.track = c.into();
        self
    }
    /// How long a change of value eases in; [`tokens::motion::LONG`] by default, zero jumps.
    pub fn ease(mut self, d: Duration) -> Self {
        self.ease = d;
        self
    }
}

impl From<Progress> for Element {
    fn from(w: Progress) -> Self {
        Element::new(w)
    }
}

impl Styled for Progress {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

/// Fills `x0..x1` of the bar `r`, rounded like the track.
fn segment(cx: &mut PaintCx, r: Rect, x0: f32, x1: f32, color: Color) {
    let w = (x1 - x0) * r.w;
    if w > 0.0 {
        let seg = Rect::new(r.x + x0 * r.w, r.y, w, r.h);
        cx.fill(cx.mirror(seg), (w.min(r.h) / 2.0).max(0.0), color);
    }
}

impl Widget for Progress {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure(&self, known: Size<Option<f32>>, _: Size<AvailableSpace>, _: &Text) -> Size<f32> {
        Size {
            width: known.width.unwrap_or(160.0),
            height: known.height.unwrap_or(4.0),
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        cx.fill(r, r.h / 2.0, cx.color(self.track));
        let s = cx.state.get::<ProgressState>();
        if self.layers.is_empty() {
            let t = now.saturating_duration_since(*s.start.get_or_insert(now));
            let p = (t.as_secs_f32() / SWEEP).fract();
            // The head leads and the tail catches up, so the segment grows
            // out of the start and shrinks into the end.
            let (tail, head) = (p * p * p, ease::out_cubic(p));
            cx.request_frame();
            let accent = cx.color(self.accent);
            return segment(cx, r, tail, head, accent);
        }
        s.shown.resize_with(self.layers.len(), Animated::default);
        let mut shown = Vec::with_capacity(self.layers.len());
        for (a, &(v, color)) in s.shown.iter_mut().zip(&self.layers) {
            a.to(v.clamp(0.0, 1.0), now, self.ease, ease::out_cubic);
            shown.push((a.get(now), color));
        }
        if s.shown.iter().any(|a| a.running(now)) {
            cx.request_frame();
        }
        shown.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (v, color) in shown {
            let c = cx.color(color);
            segment(cx, r, 0.0, v, c);
        }
    }
}

/// Seconds between two crests of the wait text passing a letter, and their
/// distance in font sizes.
const WAVE: (f32, f32) = (1.4, 6.0);

/// Text a bold wave runs through; see [`wait_text`].
pub struct WaitText {
    text: String,
    size: TextSize,
    color: Ink,
    style: Style,
}

/// One line of text for a wait of unknown length, e.g. "Loading…": its
/// letters swell to bold and back in a wave from start to end. Letters keep
/// their places, so it stays the same width. Set in the theme's fonts.
// ponytail: morphs char by char, so Arabic and Hebrew fade in and out as a
// whole instead; needs glyph runs from the shaper.
pub fn wait_text(s: impl Into<String>) -> WaitText {
    WaitText {
        text: s.into(),
        size: TextSize::Body,
        color: Ink::Content,
        style: Style::default(),
    }
}

impl WaitText {
    /// Font size, logical px or one of the theme's; [`TextSize::Body`] by default.
    pub fn size(mut self, s: impl Into<TextSize>) -> Self {
        self.size = s.into();
        self
    }
    /// Text color; the theme's ink by default.
    pub fn color(mut self, c: impl Into<Ink>) -> Self {
        self.color = c.into();
        self
    }
}

impl From<WaitText> for Element {
    fn from(w: WaitText) -> Self {
        Element::new(w)
    }
}

impl Styled for WaitText {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

/// How bold a letter `x` font sizes along is, `t` seconds in: 0 to 1.
fn swell(x: f32, t: f32) -> f32 {
    let (period, length) = WAVE;
    let c = 0.5 - 0.5 * (TAU * (t / period - x / length)).cos();
    c * c
}

struct Letter {
    morph: Morph,
    /// Start of its place in the line, and what it leaves free there when regular.
    x: f32,
    slack: f32,
}

#[derive(Default)]
struct WaveState {
    start: Option<Instant>,
    /// What `letters` were made from.
    key: u64,
    letters: Vec<Letter>,
}

impl Widget for WaitText {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure(&self, known: Size<Option<f32>>, _: Size<AvailableSpace>, text: &Text) -> Size<f32> {
        let l = text.layout(&self.text, Font::BOLD, self.size, None);
        Size {
            width: known.width.unwrap_or(l.width),
            height: known.height.unwrap_or(l.height),
        }
    }
    fn measure_key(&self) -> u64 {
        crate::idmap::hash((&self.text, self.size))
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, r, size) = (cx.now, cx.rect, cx.px(self.size));
        let (regular, bold) = (Font::DEFAULT, Font::BOLD);
        let shown = cx.text.truncate(&self.text, bold, self.size, r.w + 1.0, 1);
        if crate::text::has_rtl(&shown) {
            let s = cx.state.get::<WaveState>();
            let t = now.saturating_duration_since(*s.start.get_or_insert(now));
            let c = cx.color(self.color);
            let c = c.alpha(c.a * (0.4 + 0.6 * swell(0.0, t.as_secs_f32())));
            let w = cx.text.layout(&shown, bold, self.size, None).width;
            let at = cx.mirror(Rect::new(r.x, r.y, w, r.h));
            cx.text(&shown, regular, self.size, c, None, (at.x, at.y));
            return cx.request_frame();
        }
        let faces = (cx.text.face_id(regular), cx.text.face_id(bold));
        let key = crate::idmap::hash((&shown, faces, size.to_bits()));
        let base = r.y + cx.text.ascent(bold, self.size);
        let color = cx.color(self.color);
        cx.with_state(|s: &mut WaveState, cx| {
            if s.key != key {
                s.key = key;
                let a = cx.text.caret_stops(&shown, regular, size);
                let b = cx.text.caret_stops(&shown, bold, size);
                let letter = |(i, c)| {
                    let p = cx.glyph_path(regular, c, size)?;
                    let q = cx.glyph_path(bold, c, size)?;
                    Some(Letter {
                        morph: Morph::new(&p, &q),
                        x: b[i],
                        slack: (b[i + 1] - b[i]) - (a[i + 1] - a[i]),
                    })
                };
                s.letters = shown.chars().enumerate().filter_map(letter).collect();
            }
            let t = now.saturating_duration_since(*s.start.get_or_insert(now));
            for l in &s.letters {
                let w = swell(l.x / size, t.as_secs_f32());
                let x = r.x + l.x + l.slack * (1.0 - w) / 2.0;
                cx.path(&l.morph.at(w).offset(x, base), color);
            }
        });
        cx.request_frame();
    }
}

/// One shape for a wait of unknown length, morphing from circle to triangle
/// to pentagon and around: slow at each shape, fast in between.
pub struct Spinner {
    size: f32,
    color: Ink,
    style: Style,
}

/// A 24 px spinner.
pub fn spinner() -> Spinner {
    Spinner {
        size: 24.0,
        color: Role::Accent.into(),
        style: Style::default(),
    }
}

impl Spinner {
    /// Width and height, logical px; 24 by default.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }
    /// [`Role::Accent`] by default.
    pub fn color(mut self, c: impl Into<Ink>) -> Self {
        self.color = c.into();
        self
    }
}

impl From<Spinner> for Element {
    fn from(w: Spinner) -> Self {
        Element::new(w)
    }
}

impl Styled for Spinner {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

/// A convex shape with round corners, for a box reaching from -1 to 1: every
/// point within `round` of the polygon through `at`, clockwise from the top.
#[derive(Clone, Copy)]
struct Form {
    at: [Point; 5],
    round: f32,
}

impl Form {
    /// Five points `r` from the centre at `degrees` clockwise from the top.
    fn new(r: f32, degrees: [f32; 5], round: f32) -> Form {
        let at = degrees.map(|d| {
            let (sin, cos) = d.to_radians().sin_cos();
            [r * sin, -r * cos]
        });
        Form { at, round }
    }

    /// The spinner `t` seconds in. The three shapes cover about the same
    /// area, so the morph doesn't pulse.
    fn at(t: f32) -> Form {
        let shapes = [
            Form::new(0.0, [0.0; 5], 0.8),
            // The lower corners are two points each, which part for the pentagon.
            Form::new(0.75, [0.0, 120.0, 120.0, 240.0, 240.0], 0.25),
            Form::new(0.66, [0.0, 72.0, 144.0, 216.0, 288.0], 0.22),
        ];
        let leg = (t / LEG).rem_euclid(3.0);
        let (i, k) = (leg as usize % 3, ease::in_out_cubic(leg.fract()));
        let (a, b) = (shapes[i], shapes[(i + 1) % 3]);
        Form {
            at: std::array::from_fn(|i| std::array::from_fn(|xy| a.at[i][xy].lerp(b.at[i][xy], k))),
            round: a.round.lerp(b.round, k),
        }
    }

    /// The outline around `c`, scaled by `r`.
    fn path(&self, c: Point, r: f32) -> Path {
        let mut at = self.at.to_vec();
        at.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-4);
        let at: Vec<Point> = (at.iter())
            .map(|p| [c[0] + r * p[0], c[1] + r * p[1]])
            .collect();
        let (n, round) = (at.len(), r * self.round);
        if n == 1 {
            return Path {
                contours: vec![arc(at[0], round, 0.0, TAU).collect()],
            };
        }
        // Where the edge from corner `i` to the next one faces.
        let facing = |i: usize| {
            let (a, b) = (at[i % n], at[(i + 1) % n]);
            (a[0] - b[0]).atan2(b[1] - a[1])
        };
        let mut outline: Vec<Quad> = Vec::new();
        for (i, &p) in at.iter().enumerate() {
            let a = facing(i + n - 1);
            let corner = arc(p, round, a, a + (facing(i) - a).rem_euclid(TAU));
            for q in corner {
                if let Some(last) = outline.last().map(|l| l[2]).filter(|&l| l != q[0]) {
                    outline.push(line(last, q[0]));
                }
                outline.push(q);
            }
        }
        outline.push(line(outline[outline.len() - 1][2], outline[0][0]));
        Path {
            contours: vec![outline],
        }
    }
}

fn line(a: Point, b: Point) -> Quad {
    [a, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], b]
}

/// Circular arc around `c` from angle `a0` to `a1` (radians, either way) as
/// quadratics of at most 45° each.
fn arc(c: Point, r: f32, a0: f32, a1: f32) -> impl Iterator<Item = Quad> {
    let n = ((a1 - a0).abs() / (PI / 4.0)).ceil().max(1.0) as usize;
    let step = (a1 - a0) / n as f32;
    let at = move |a: f32, d: f32| [c[0] + d * a.cos(), c[1] + d * a.sin()];
    (0..n).map(move |i| {
        let a = a0 + step * i as f32;
        let ctrl = r / (step / 2.0).cos();
        [at(a, r), at(a + step / 2.0, ctrl), at(a + step, r)]
    })
}

impl Widget for Spinner {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure(&self, _: Size<Option<f32>>, _: Size<AvailableSpace>, _: &Text) -> Size<f32> {
        Size::length(self.size)
    }
    fn measure_key(&self) -> u64 {
        self.size.to_bits() as u64
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        let s = cx.state.get::<ProgressState>();
        let t = now.saturating_duration_since(*s.start.get_or_insert(now));
        let c = [r.x + r.w / 2.0, r.y + r.h / 2.0];
        let form = Form::at(t.as_secs_f32()).path(c, self.size / 2.0);
        cx.path(&form, cx.color(self.color));
        cx.request_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spinner_stays_closed_convex_and_in_its_box() {
        for i in 0..240 {
            let t = i as f32 * LEG * 3.0 / 240.0;
            let q = &Form::at(t).path([0.0, 0.0], 50.0).contours[0];
            let mut area = 0.0;
            for (a, b) in q.iter().zip(q.iter().cycle().skip(1)) {
                let gap = (a[2][0] - b[0][0]).hypot(a[2][1] - b[0][1]);
                assert!(gap < 1e-3, "gap {gap} at {t}");
                let (u, v) = (
                    [a[2][0] - a[1][0], a[2][1] - a[1][1]],
                    [b[1][0] - b[0][0], b[1][1] - b[0][1]],
                );
                assert!(u[0] * v[1] - u[1] * v[0] > -0.01, "dent at {t}");
                area += (a[0][0] * a[2][1] - a[2][0] * a[0][1]) / 2.0;
            }
            assert!(q.iter().flatten().flatten().all(|v| v.abs() <= 52.0));
            assert!((4200.0..5800.0).contains(&area), "area {area} at {t}");
        }
    }

    #[test]
    fn the_spinner_lingers_on_each_shape() {
        let moved = |t: f32| (Form::at(t + 0.05).round - Form::at(t).round).abs();
        assert!(moved(LEG * 0.5) > 10.0 * moved(0.0));
    }
}
