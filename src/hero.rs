use web_time::Instant;

use crate::anim::{self, Lerp, ease};
use crate::idmap::{IdMap, IdSet, hash};
use crate::render::Rect;
use crate::tokens;

/// Where a picture shared through [`PaintCx::hero`](crate::PaintCx::hero) is
/// drawn this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// The box to draw in now.
    pub rect: Rect,
    /// The box it set off from; the widget's own when it didn't fly.
    pub from: Rect,
    /// Eased progress: 0 at `from`, 1 at rest.
    pub t: f32,
}

/// What a widget painted for its hero, for the runtime to fade what lies over it.
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    /// Whether it went to the scene drawn over everything.
    pub(crate) top: bool,
    /// First instance of the picture, and the first one after it.
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// Opacity of what lies over the picture.
    pub(crate) over: f32,
}

struct Held {
    node: u64,
    /// As last drawn.
    rect: Rect,
    from: Rect,
    start: Option<Instant>,
    /// First and last frame it was held.
    since: u64,
    drawn: u64,
}

/// Which node shows each shared picture, and where.
#[derive(Default)]
pub(crate) struct Heroes {
    held: IdMap<Held>,
    /// Hashed (tag, node) pairs painted last frame and so far in this one.
    known: IdSet,
    met: IdSet,
    /// Holders that will be painted this frame.
    live: IdSet,
    frame: u64,
}

impl Heroes {
    /// Starts a frame that paints the `visible` nodes.
    pub(crate) fn begin(&mut self, visible: impl Iterator<Item = u64>) {
        self.frame += 1;
        self.known = std::mem::take(&mut self.met);
        self.live.clear();
        if !self.held.is_empty() {
            let holders: IdSet = self.held.values().map(|h| h.node).collect();
            self.live.extend(visible.filter(|n| holders.contains(n)));
        }
    }

    pub(crate) fn end(&mut self) {
        let frame = self.frame;
        self.held.retain(|_, h| h.drawn == frame);
    }

    /// Where `node` draws `tag`, resting at `rest`; `None` while another node shows it.
    pub(crate) fn claim(
        &mut self,
        tag: u64,
        node: u64,
        rest: Rect,
        now: Instant,
    ) -> Option<Flight> {
        let pair = hash((tag, node));
        let waited = self.known.contains(&pair);
        self.met.insert(pair);
        let frame = self.frame;
        let h = self.held.entry(tag).or_insert(Held {
            node,
            rect: rest,
            from: rest,
            start: None,
            since: frame,
            drawn: frame,
        });
        if h.node != node {
            // Tiles paint before the overlay over them, so whether the holder
            // is still there comes from the tree, not from who painted.
            if waited && self.live.contains(&h.node) {
                return None;
            }
            // Two that appear together have nowhere to fly from.
            let start = (h.since < frame && h.rect != rest).then_some(now);
            *h = Held {
                node,
                rect: h.rect,
                from: h.rect,
                start,
                since: frame,
                drawn: frame,
            };
            self.live.insert(node);
        }
        let t = (h.start).map_or(1.0, |s| anim::progress(s, now, tokens::motion::LONG));
        if t >= 1.0 {
            h.start = None;
            h.from = rest;
        }
        let t = ease::in_out_cubic(t);
        let (a, b) = (h.from, rest);
        h.rect = match h.start {
            Some(_) => Rect::new(
                a.x.lerp(b.x, t),
                a.y.lerp(b.y, t),
                a.w.lerp(b.w, t),
                a.h.lerp(b.h, t),
            ),
            None => rest,
        };
        h.drawn = frame;
        Some(Flight {
            rect: h.rect,
            from: h.from,
            t: if h.start.is_some() {
                t.min(1.0 - f32::EPSILON)
            } else {
                1.0
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::time::Duration;

    use super::*;
    use crate::widget::{Element, PaintCx, Widget};
    use crate::widgets::{Styled, column, overlay};
    use crate::{App, Bench, Color};

    thread_local!(static SEEN: RefCell<Vec<(char, Flight)>> = Default::default());

    /// A picture of one size, logged as it paints.
    struct Pic(char, f32);
    impl Widget for Pic {
        fn style(&self) -> taffy::Style {
            taffy::Style {
                size: taffy::Size::from_lengths(self.1, self.1),
                ..Default::default()
            }
        }
        fn paint(&self, cx: &mut PaintCx) {
            cx.hero("pic", cx.rect, |cx, f| {
                SEEN.with(|s| s.borrow_mut().push((self.0, f)));
                cx.fill(f.rect, 0.0, Color::BLACK);
            });
            cx.fill(cx.rect, 0.0, Color::WHITE);
        }
    }

    #[derive(Default)]
    struct Shop {
        open: bool,
        no_tile: bool,
    }
    impl App for Shop {
        fn view(&self) -> Element {
            let mut c = vec![];
            if !self.no_tile {
                c.push(Element::new(Pic('t', 20.0)).key("tile"));
            }
            if self.open {
                let card = column([Element::new(Pic('c', 100.0))]).padding(50.0);
                c.push(Element::from(overlay(card)).key("card"));
            }
            column(c).into()
        }
    }

    fn seen(b: &mut Bench<Shop>) -> Vec<(char, Flight)> {
        SEEN.take();
        b.paint();
        SEEN.take()
    }

    fn part(b: &mut Bench<Shop>, ms: u64) -> (char, Flight) {
        b.advance(Duration::from_millis(ms));
        let s = seen(b);
        assert_eq!(s.len(), 1, "one widget shows it: {s:?}");
        s[0]
    }

    const TILE: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 20.0,
        h: 20.0,
    };
    const CARD: Rect = Rect {
        x: 50.0,
        y: 50.0,
        w: 100.0,
        h: 100.0,
    };

    #[test]
    fn it_flies_to_the_card_and_back() {
        let mut b = Bench::new(Shop::default(), (300.0, 300.0));
        let s = seen(&mut b);
        assert_eq!((s[0].0, s[0].1.rect, s[0].1.t), ('t', TILE, 1.0));

        b.update(|a| a.open = true);
        let (who, f) = part(&mut b, 100);
        assert_eq!((who, f.from), ('c', TILE));
        assert!(
            f.t > 0.0 && f.t < 1.0 && f.rect.w > 20.0 && f.rect.w < 100.0,
            "{f:?}"
        );
        let (who, f) = part(&mut b, 400);
        assert_eq!((who, f.rect, f.t), ('c', CARD, 1.0));

        b.update(|a| a.open = false);
        let (who, f) = part(&mut b, 100);
        assert_eq!((who, f.from), ('t', CARD));
        assert!(f.rect.w > 20.0 && f.rect.w < 100.0, "{f:?}");
        let (who, f) = part(&mut b, 400);
        assert_eq!((who, f.rect, f.t), ('t', TILE, 1.0));
    }

    #[test]
    fn closing_mid_flight_turns_around_in_place() {
        let mut b = Bench::new(Shop::default(), (300.0, 300.0));
        b.paint();
        b.update(|a| a.open = true);
        let (_, there) = part(&mut b, 150);
        b.update(|a| a.open = false);
        let (who, back) = part(&mut b, 1);
        assert_eq!(who, 't');
        assert_eq!(back.from, there.rect);
    }

    #[test]
    fn with_no_source_it_just_appears() {
        let app = Shop {
            no_tile: true,
            ..Shop::default()
        };
        let mut b = Bench::new(app, (300.0, 300.0));
        b.paint();
        b.update(|a| a.open = true);
        let (who, f) = part(&mut b, 1);
        assert_eq!((who, f.rect, f.t), ('c', CARD, 1.0));
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn what_lies_on_it_fades_in_as_it_lands() {
        let mut b = Bench::new(Shop::default(), (300.0, 300.0));
        b.paint();
        b.update(|a| a.open = true);
        let red = |b: &mut Bench<Shop>, ms, at: usize| {
            b.advance(Duration::from_millis(ms));
            b.shot(1.0).rgba[(at * 300 + at) * 4]
        };
        assert_eq!(red(&mut b, 100, 25), 0, "bare in flight");
        let half = red(&mut b, 130, 100);
        assert!(half > 0 && half < 255, "fading in: {half}");
        assert_eq!(red(&mut b, 300, 100), 255, "covered at rest");
    }
}
