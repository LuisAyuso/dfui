//! The bar that shows how far a scroller is, and drags it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use taffy::{Position, Style};
use web_time::Instant;

use crate::anim::{Animated, ease};
use crate::render::Rect;
use crate::theme::Role;
use crate::tokens::motion;
use crate::widget::{Element, Event, EventCx, PaintCx, Widget};

/// When the scrollbar of a `scroll`, `list` or `table` shows: a light track
/// with a thumb in the accent color, as long as the part in view is of the
/// whole. A mouse drags the thumb or presses the track to go there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scrollbar {
    /// Slides in over the content while it scrolls or the mouse is at that
    /// edge, and out again, slower, when left alone.
    #[default]
    Auto,
    /// Stays, in a strip of its own beside the content.
    Always,
    /// Never.
    Hidden,
}

const THICK: f32 = 6.0;
const MARGIN: f32 = 3.0;
/// The strip it takes, where it takes presses.
pub(crate) const STRIP: f32 = THICK + 2.0 * MARGIN;
/// How near its edge the mouse brings it in.
const NEAR: f32 = 20.0;
/// The shortest thumb, still easy to grab.
const LEAST: f32 = 24.0;
/// Left alone this long, it leaves.
pub(crate) const LINGER: Duration = Duration::from_millis(800);
pub(crate) const ENTER: Duration = motion::SHORT;
pub(crate) const LEAVE: Duration = motion::LONG;

impl Scrollbar {
    /// What to reserve beside the content.
    pub(crate) fn gutter(self) -> f32 {
        match self {
            Scrollbar::Always => STRIP,
            _ => 0.0,
        }
    }
}

/// Where a scroller is along its axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Span {
    pub offset: f32,
    pub max: f32,
    pub view: f32,
}

/// Which edge of `rect` a bar is at, and what it shows.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    pub rect: Rect,
    pub horizontal: bool,
    pub rtl: bool,
    pub show: Scrollbar,
    pub span: Span,
}

impl Edge {
    fn track(&self) -> Rect {
        let r = self.rect;
        let long = |l: f32| (l - 2.0 * MARGIN).max(0.0);
        match (self.horizontal, self.rtl) {
            (true, _) => {
                let y = r.y + r.h - MARGIN - THICK;
                Rect::new(r.x + MARGIN, y, long(r.w), THICK)
            }
            (false, true) => Rect::new(r.x + MARGIN, r.y + MARGIN, THICK, long(r.h)),
            (false, false) => {
                let x = r.x + r.w - MARGIN - THICK;
                Rect::new(x, r.y + MARGIN, THICK, long(r.h))
            }
        }
    }

    /// The thumb's start along the track, its length and the track's.
    fn thumb(&self) -> (f32, f32, f32) {
        let (t, s) = (self.track(), self.span);
        let track = if self.horizontal { t.w } else { t.h };
        let len = track * s.view / (s.view + s.max).max(1.0);
        let len = len.max(LEAST).min(track);
        let part = if s.max > 0.0 { s.offset / s.max } else { 0.0 };
        let part = part.clamp(0.0, 1.0);
        // Sideways, offsets count from the side text starts at.
        let part = match self.horizontal && self.rtl {
            true => 1.0 - part,
            false => part,
        };
        ((track - len) * part, len, track)
    }

    /// The offset that puts the thumb's start at `at` along the track.
    fn offset(&self, at: f32) -> f32 {
        let (_, len, track) = self.thumb();
        let part = (at / (track - len).max(1.0)).clamp(0.0, 1.0);
        let part = match self.horizontal && self.rtl {
            true => 1.0 - part,
            false => part,
        };
        part * self.span.max
    }

    fn along(&self, x: f32, y: f32) -> f32 {
        let t = self.track();
        if self.horizontal { x - t.x } else { y - t.y }
    }

    /// How far (`x`, `y`) is from the edge the bar is at.
    fn away(&self, x: f32, y: f32) -> f32 {
        let r = self.rect;
        match (self.horizontal, self.rtl) {
            (true, _) => r.y + r.h - y,
            (false, true) => x - r.x,
            (false, false) => r.x + r.w - x,
        }
    }
}

/// A scrollbar's state, for the widget that draws it.
#[derive(Default)]
pub(crate) struct Bar {
    pub(crate) shown: Animated<f32>,
    used: Option<Instant>,
    /// The mouse is at its edge.
    near: bool,
    /// Where along the thumb it is held.
    grab: Option<f32>,
    painted: bool,
}

impl Bar {
    /// Shows it for a while: its scroller moved.
    pub(crate) fn touch(&mut self, now: Instant) {
        self.used = Some(self.used.map_or(now, |t| t.max(now)));
    }

    pub(crate) fn paint(&mut self, cx: &mut PaintCx, e: &Edge) {
        let now = cx.now;
        if !std::mem::replace(&mut self.painted, true) {
            // Where it starts isn't scrolling.
            self.used = None;
        }
        let always = e.show == Scrollbar::Always;
        let leaves = self.used.map(|t| t + LINGER).filter(|&t| t > now);
        let some = e.show == Scrollbar::Auto && e.span.max > 0.0;
        let held = self.near || self.grab.is_some();
        let want = always || (some && (held || leaves.is_some()));
        let (to, time) = if want { (1.0, ENTER) } else { (0.0, LEAVE) };
        self.shown.to(to, now, time, ease::out_cubic);
        if self.shown.running(now) {
            cx.request_frame();
        }
        if let Some(t) = leaves.filter(|_| some && !held) {
            cx.request_frame_at(t);
        }
        let shown = self.shown.get(now);
        if shown <= 0.0 || e.show == Scrollbar::Hidden {
            return;
        }
        let out = (1.0 - shown) * STRIP;
        let mut track = e.track();
        match (e.horizontal, e.rtl) {
            (true, _) => track.y += out,
            (false, true) => track.x -= out,
            (false, false) => track.x += out,
        }
        let (start, len, _) = e.thumb();
        let thumb = match e.horizontal {
            true => Rect::new(track.x + start, track.y, len, THICK),
            false => Rect::new(track.x, track.y + start, THICK, len),
        };
        cx.with_clip(e.rect, |cx| {
            cx.fill(track, THICK / 2.0, cx.color(Role::Track));
            cx.fill(thumb, THICK / 2.0, cx.color(Role::Accent));
        });
    }

    /// Takes the mouse at the bar; the offset to scroll to, if it moves.
    pub(crate) fn event(&mut self, ev: &Event, cx: &mut EventCx, e: &Edge) -> Option<f32> {
        if e.show == Scrollbar::Hidden {
            return None;
        }
        let at_edge = |x: f32, y: f32, within: f32| {
            let inside = e.rect.contains(x, y) && cx.clip.contains(x, y);
            cx.mouse && e.span.max > 0.0 && inside && e.away(x, y) <= within
        };
        match *ev {
            Event::PointerMove { x, y } => {
                if let Some(grab) = self.grab {
                    cx.request_redraw();
                    return Some(e.offset(e.along(x, y) - grab));
                }
                let near = at_edge(x, y, NEAR);
                if near != self.near {
                    self.near = near;
                    self.touch(cx.now);
                    cx.request_redraw();
                }
            }
            Event::PointerDown { x, y } if at_edge(x, y, STRIP) => {
                let (start, len, _) = e.thumb();
                let on = e.along(x, y) - start;
                let held = (0.0..=len).contains(&on);
                let grab = if held { on } else { len / 2.0 };
                self.grab = Some(grab);
                cx.capture();
                cx.keep_focus = true;
                cx.stop();
                cx.request_redraw();
                return Some(match held {
                    true => e.span.offset,
                    false => e.offset(e.along(x, y) - grab),
                });
            }
            Event::PointerUp { .. } | Event::Cancel if self.grab.take().is_some() => {
                self.touch(cx.now);
                cx.request_redraw();
            }
            Event::Leave if std::mem::take(&mut self.near) => {
                self.touch(cx.now);
                cx.request_redraw();
            }
            _ => {}
        }
        None
    }
}

/// What a scroller and the bar over it tell each other.
#[derive(Default)]
pub(crate) struct Link {
    pub span: Cell<Span>,
    /// When the scroller last moved by its own input.
    pub used: Cell<Option<Instant>>,
    /// Where the bar wants it.
    pub jump: Cell<Option<f32>>,
    /// The scroller's id, if it builds its content for where it is.
    pub rebuild: Cell<Option<u64>>,
}

/// The bar of the scroller it is a child of, drawn over the others.
pub(crate) struct ScrollerBar {
    /// Filled in from the scroller's state, which outlives this widget.
    link: Rc<RefCell<Rc<Link>>>,
    pub show: Scrollbar,
    pub horizontal: bool,
}

impl ScrollerBar {
    pub(crate) fn over(link: &Rc<RefCell<Rc<Link>>>, show: Scrollbar, horizontal: bool) -> Element {
        Element::new(ScrollerBar {
            link: link.clone(),
            show,
            horizontal,
        })
    }

    fn edge(&self, rect: Rect, rtl: bool) -> Edge {
        Edge {
            rect,
            horizontal: self.horizontal,
            rtl,
            show: self.show,
            span: self.link.borrow().span.get(),
        }
    }
}

impl Widget for ScrollerBar {
    fn style(&self) -> Style {
        Style {
            position: Position::Absolute,
            ..Style::default()
        }
    }
    fn pinned(&self) -> bool {
        true
    }
    fn paint(&self, cx: &mut PaintCx) {
        let e = self.edge(cx.rect, cx.direction().is_rtl());
        let used = self.link.borrow().used.take();
        cx.with_state(|bar: &mut Bar, cx| {
            if let Some(t) = used {
                bar.touch(t);
            }
            bar.paint(cx, &e);
        });
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let e = self.edge(cx.rect, cx.direction().is_rtl());
        let to = cx.with_state(|bar: &mut Bar, cx| bar.event(ev, cx, &e));
        if let Some(to) = to {
            let link = self.link.borrow();
            link.jump.set(Some(to));
            if let Some(id) = link.rebuild.get() {
                cx.updates.push((id, Box::new(|_| {})));
            }
        }
    }
}
