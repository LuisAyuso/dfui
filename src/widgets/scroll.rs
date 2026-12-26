use crate::tokens;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use taffy::{Direction, Display, Overflow, Point, Style};
use web_time::Instant;

use super::Styled;
use super::scrollbar::{Link, Scrollbar, ScrollerBar, Span};
use crate::anim::{Animated, ease};
use crate::kinetic::{Bounce, Drag, resist, resisted};
use crate::render::Rect;
use crate::widget::{BuildCx, Element, Event, EventCx, PaintCx, Placement, State, Widget};

#[derive(Default)]
pub(crate) struct ScrollState {
    pub offset: f32,
    /// Largest offset, from the last layout.
    pub max: f32,
    pub drag: Drag,
    /// How far past an end the content shows, and its way back.
    pub over: f32,
    pub bounce: Option<Bounce>,
    /// Whether the interface reads right to left here: sideways, offsets
    /// count from the right.
    rtl: bool,
    /// The `start_at` already applied.
    start: Option<f32>,
    /// The `reveal` span already applied, and the glide toward it.
    revealed: Option<(f32, f32)>,
    glide: Option<Animated<f32>>,
    /// A `revealed` descendant's box, relative to the scroller, from placement.
    pub(crate) marked: Option<Rect>,
    pub(crate) link: Rc<Link>,
}

impl ScrollState {
    /// Takes the offset the scrollbar was dragged to; whether it was.
    pub(crate) fn jump(&mut self) -> bool {
        let to = self.link.jump.take();
        if let Some(o) = to {
            self.drag.stop();
            self.glide = None;
            self.offset = o;
        }
        to.is_some()
    }

    /// Moves a fling, and the bounce at its end, on to `now`.
    pub(crate) fn advance(&mut self, now: Instant) {
        if let Some((o, hit)) = self.drag.fling_to(now, self.max) {
            self.offset = o;
            if let Some((t, v)) = hit.filter(|_| self.max > 0.0) {
                self.bounce = Some(Bounce::new(t, self.over, v));
            }
        }
        if let Some(b) = self.bounce {
            let over = b.at(now).filter(|_| self.max > 0.0);
            self.over = over.unwrap_or(0.0);
            self.bounce = over.and(self.bounce);
        }
    }

    /// Still on its way after [`advance`](Self::advance).
    pub(crate) fn moving(&self) -> bool {
        self.drag.flinging() || self.bounce.is_some()
    }

    /// Where the content shows.
    pub(crate) fn shown(&self) -> f32 {
        self.offset + self.over
    }

    /// The finger let go: what is past the end springs back.
    fn release(&mut self, now: Instant) -> bool {
        let out = self.over != 0.0;
        if out {
            if self.drag.speed() * self.over > 0.0 {
                self.drag.stop();
            }
            self.bounce = Some(Bounce::new(now, self.over, 0.0));
        }
        out
    }
}

/// How long `reveal` takes to bring its span into view.
const GLIDE: Duration = tokens::motion::MEDIUM;

/// Scroll view; drag (touch, flings on release) or wheel. Children are clipped.
pub struct Scroll {
    /// What scrolls, and the bar over it.
    children: [Element; 2],
    link: Rc<RefCell<Rc<Link>>>,
    bar: Scrollbar,
    style: Style,
    stick: bool,
    start: Option<f32>,
    horizontal: bool,
    reveal: Option<(f32, f32)>,
}

/// Vertical scroll view: wheel, drag and fling, clipping `child` to its box.
/// [`horizontal`](Scroll::horizontal) makes it scroll sideways instead.
///
/// It's as tall as its parent gives it, but a flex parent grows to fit its
/// content unless told not to: give every flex box between the window and
/// the scroll `.fill()` (not just `.grow(1.0)`), or the scroll grows to the
/// whole list and never scrolls.
#[doc = example!("scroll")]
pub fn scroll(child: impl Into<Element>) -> Scroll {
    let link = Rc::default();
    let bar = Scrollbar::default();
    Scroll {
        children: [child.into(), ScrollerBar::over(&link, bar, false)],
        link,
        bar,
        style: Style {
            display: Display::Block,
            overflow: Point {
                x: Overflow::Hidden,
                y: Overflow::Scroll,
            },
            scrollbar_width: 0.0,
            ..Style::default()
        },
        stick: false,
        start: None,
        horizontal: false,
        reveal: None,
    }
}

impl Scroll {
    /// Follows the end as content grows, e.g. for a log. Scrolling away stops
    /// that until the user scrolls back to the end.
    pub fn stick_to_end(mut self) -> Self {
        self.stick = true;
        self
    }
    /// Jumps to this fraction of the range, 0 top to 1 bottom, whenever the
    /// value changes; the user scrolls freely after that.
    pub fn start_at(mut self, fraction: f32) -> Self {
        self.start = Some(fraction);
        self
    }
    /// Scrolls sideways instead: a row wider than its box, like a shelf of
    /// posters. Drags and sideways wheel or touchpad motion (or shift+wheel)
    /// move it; a plain vertical wheel passes through to the page around it.
    /// Give the row's items `.shrink(0.0)`, or the row squeezes them into the box.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self.children[1] = ScrollerBar::over(&self.link, self.bar, true);
        // As a flex row the child keeps its items' width; a block would stretch
        // it to the box, hiding how far the items reach.
        self.style.display = Display::Flex;
        self.style.overflow = Point {
            x: Overflow::Scroll,
            y: Overflow::Hidden,
        };
        self
    }
    /// When its scrollbar shows; [`Scrollbar::Auto`] by default.
    pub fn scrollbar(mut self, show: Scrollbar) -> Self {
        self.bar = show;
        self.style.scrollbar_width = show.gutter();
        self.children[1] = ScrollerBar::over(&self.link, show, self.horizontal);
        self
    }
    /// Glides the least distance that shows `span` (start and end along the
    /// scroll axis, in content px) whenever it changes, e.g. the item with
    /// keyboard focus; the user scrolls freely after that.
    pub fn reveal(mut self, span: (f32, f32)) -> Self {
        self.reveal = Some(span);
        self
    }
}

/// A child its enclosing scroll can bring into view; see [`revealed`].
pub struct Revealed {
    child: [Element; 1],
    style: Style,
    on: bool,
}

/// `child`, which the nearest enclosing [`scroll()`] glides into view while
/// `on`, e.g. the current row of a list: it moves when the child's place
/// changes or `on` moves to another child, and the user scrolls freely in
/// between. Keep the wrapper on every row and switch `on`, so rows keep
/// their state as the mark moves.
pub fn revealed(on: bool, child: impl Into<Element>) -> Revealed {
    Revealed {
        child: [child.into()],
        style: Style {
            flex_direction: taffy::FlexDirection::Column,
            ..Style::default()
        },
        on,
    }
}

impl From<Revealed> for Element {
    fn from(w: Revealed) -> Self {
        Element::new(w)
    }
}

impl Styled for Revealed {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Revealed {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn reveals(&self) -> bool {
        self.on
    }
}

/// The offset nearest `from` that shows `span` in a `view` long box, its start
/// if it doesn't fit, within `0..=max`.
fn reveal_offset(from: f32, span: (f32, f32), view: f32, max: f32) -> f32 {
    from.max(span.1 - view).min(span.0).clamp(0.0, max)
}

impl From<Scroll> for Element {
    fn from(w: Scroll) -> Self {
        Element::new(w)
    }
}

impl Styled for Scroll {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Scroll {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.children
    }
    fn expand(&self, cx: &mut BuildCx) {
        let rtl = cx.scope.get::<Direction>().is_some_and(|d| d.is_rtl());
        let s = cx.state.get::<ScrollState>();
        s.rtl = rtl;
        *self.link.borrow_mut() = s.link.clone();
    }
    fn scrolls(&self) -> bool {
        true
    }
    fn scroll(&self, state: &mut State, at: Placement, now: Instant) -> Option<(f32, f32)> {
        let s = state.get::<ScrollState>();
        s.jump();
        s.advance(now);
        let (view, length) = match self.horizontal {
            true => (at.clip.w, at.content.width),
            false => (at.clip.h, at.content.height),
        };
        let max = (length - view).max(0.0);
        let want = self.reveal.or(s.marked.map(|r| match self.horizontal {
            true if s.rtl => (view - r.x - r.w, view - r.x),
            true => (r.x, r.x + r.w),
            false => (r.y, r.y + r.h),
        }));
        if want != s.revealed {
            if let Some(span) = want {
                let mut glide = Animated::default();
                glide.to(s.offset, now, GLIDE, ease::out_cubic);
                glide.to(
                    reveal_offset(s.offset, span, view, max),
                    now,
                    GLIDE,
                    ease::out_cubic,
                );
                s.glide = Some(glide);
            }
            s.revealed = want;
        }
        if let Some(g) = &s.glide {
            s.offset = g.get(now);
            if !g.running(now) {
                s.glide = None;
            }
        }
        if self.stick && s.offset >= s.max - 1.0 {
            s.offset = max;
        }
        if self.start != s.start {
            if let Some(f) = self.start {
                s.offset = max * f;
            }
            s.start = self.start;
        }
        // Content that shrank (a long list swapped for a short one) mustn't
        // leave the offset past its end, showing nothing.
        s.offset = s.offset.clamp(0.0, max);
        s.max = max;
        let offset = s.offset;
        s.link.span.set(Span { offset, max, view });
        if s.moving() || s.glide.is_some() {
            s.link.used.set(Some(now));
        }
        Some(match self.horizontal {
            true if s.rtl => (-s.shown(), 0.0),
            true => (s.shown(), 0.0),
            false => (0.0, s.shown()),
        })
    }
    fn paint(&self, cx: &mut PaintCx) {
        let s = cx.state.get::<ScrollState>();
        if s.moving() || s.glide.is_some() {
            cx.request_placement();
        }
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let range = range(cx, self.horizontal);
        drag_scroll(ev, cx, self.horizontal, range, |st| st.get::<ScrollState>());
    }
}

/// Px of children out of view, and in view, of the scroller `cx` is for.
pub(crate) fn range(cx: &EventCx, horizontal: bool) -> (f32, f32) {
    let (content, view) = match horizontal {
        true => (cx.content.width, cx.rect.w),
        false => (cx.content.height, cx.rect.h),
    };
    ((content - view).max(0.0), view)
}

/// A finger on content this far past its end stops it there; closer, it taps.
const CAUGHT: f32 = 4.0;

/// Px/s that wheeling into an end by 1 px bounces with.
const WHEEL_HIT: f32 = 15.0;

/// Wheel, drag and fling through [`range`] for a scroller whose [`ScrollState`] `get` finds.
pub(crate) fn drag_scroll(
    ev: &Event,
    cx: &mut EventCx,
    horizontal: bool,
    (max, view): (f32, f32),
    get: impl FnOnce(&mut State) -> &mut ScrollState,
) {
    let rtl = cx.direction().is_rtl();
    let along = |x: f32, y: f32| match (horizontal, rtl) {
        (true, true) => -x,
        (true, false) => x,
        (false, _) => y,
    };
    let hit = |x, y| cx.rect.contains(x, y) && cx.clip.contains(x, y);
    let (now, mouse) = (cx.now, cx.mouse);
    let s = get(cx.state);
    s.max = max;
    let (mut capture, mut redraw, mut stop) = (false, false, false);
    match *ev {
        Event::PointerDown { x, y } if hit(x, y) => {
            // Catching a fling isn't a tap on what's under the finger.
            capture = s.drag.flinging() || !mouse && s.over.abs() > CAUGHT;
            s.glide = None;
            s.bounce = None;
            let from = s.offset + resisted(s.over, view);
            s.drag.down(along(x, y), from, now);
        }
        Event::PointerMove { x, y } => {
            if let Some(o) = s.drag.moved(along(x, y), now) {
                s.offset = o.clamp(0.0, max);
                s.over = match max > 0.0 {
                    true => resist(o - s.offset, view),
                    false => 0.0,
                };
                (capture, redraw) = (true, true);
            }
        }
        Event::PointerUp { x, y } if s.drag.pressed() => {
            redraw = s.drag.up(along(x, y), s.offset, now);
            redraw |= s.release(now);
        }
        Event::Cancel if s.drag.pressed() => {
            s.drag.cancel();
            redraw = s.release(now);
        }
        // Only motion along this axis; the rest is for scrollers around it.
        Event::Wheel { x, y, dx, dy } if hit(x, y) && along(dx, dy) != 0.0 => {
            s.drag.stop();
            s.glide = None;
            let to = s.offset + along(dx, dy);
            let end = to.clamp(0.0, max);
            if end != to && end != s.offset {
                let v = along(dx, dy) * WHEEL_HIT;
                s.bounce = Some(Bounce::new(now, s.over, v));
            }
            s.offset = end;
            (redraw, stop) = (true, true);
        }
        _ => {}
    }
    if redraw {
        s.link.used.set(Some(now));
    }
    if capture {
        cx.capture();
    }
    if redraw {
        cx.request_redraw();
    }
    if stop {
        cx.stop();
    }
}
