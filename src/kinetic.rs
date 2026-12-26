//! Drag-to-scroll with fling, for widgets that scroll themselves.

use std::time::Duration;

use web_time::Instant;

/// Movement before a press becomes a drag, px.
const DRAG_SLOP: f32 = 6.0;
/// Fling speed decays as e^(-t/τ) seconds, so a fling travels v·τ in total.
const FRICTION_TAU: f32 = 0.35;
/// Release speeds below this (px/s) don't fling.
const MIN_FLING: f32 = 50.0;
/// A fling stops once it slows below this (px/s).
const STOP_SPEED: f32 = 10.0;
/// Only pointer samples this recent count toward the release velocity, so a
/// drag that pauses before lifting doesn't fling.
const VELOCITY_WINDOW: Duration = Duration::from_millis(100);

/// One axis of drag and fling. Feed it pointer events with the widget's
/// scroll offset; it returns new offsets, which the widget clamps and stores.
#[derive(Default)]
pub struct Drag {
    /// Pointer and offset at the press.
    start: Option<(f32, f32)>,
    dragging: bool,
    /// Recent (time, pointer position) while pressed.
    samples: Vec<(Instant, f32)>,
    fling: Option<Fling>,
}

#[derive(Clone, Copy)]
struct Fling {
    start: Instant,
    from: f32,
    /// Offset speed at release, px/s.
    v: f32,
}

impl Drag {
    /// A press at `pos` with the content at `offset`; stops any fling.
    pub fn down(&mut self, pos: f32, offset: f32, now: Instant) {
        self.fling = None;
        self.start = Some((pos, offset));
        self.dragging = false;
        self.samples = vec![(now, pos)];
    }

    /// The offset following the pointer once it has moved past the drag
    /// slop, `None` before (still a tap) or without a press. Capture the
    /// pointer while it returns `Some`.
    pub fn moved(&mut self, pos: f32, now: Instant) -> Option<f32> {
        let (start, from) = self.start?;
        self.samples
            .retain(|(t, _)| now.saturating_duration_since(*t) <= VELOCITY_WINDOW);
        self.samples.push((now, pos));
        self.dragging |= (pos - start).abs() > DRAG_SLOP;
        // Content moves with the finger, so the offset moves against it.
        self.dragging.then_some(from - (pos - start))
    }

    /// Release at `pos`; flings from `offset` if the pointer was moving fast.
    /// Returns whether this was a drag rather than a tap.
    pub fn up(&mut self, pos: f32, offset: f32, now: Instant) -> bool {
        let dragged = std::mem::take(&mut self.dragging);
        if dragged {
            self.samples.push((now, pos));
            let v = -velocity(&self.samples, now);
            if v.abs() > MIN_FLING {
                self.fling = Some(Fling {
                    start: now,
                    from: offset,
                    v,
                });
            }
        }
        self.start = None;
        self.samples.clear();
        dragged
    }

    /// Drops the press, and with it the drag, without a fling.
    pub fn cancel(&mut self) {
        self.start = None;
        self.dragging = false;
        self.samples.clear();
    }

    /// Stops a fling, e.g. when the wheel or code moves the content.
    pub fn stop(&mut self) {
        self.fling = None;
    }

    /// Moves the press's start offset and a fling's origin by `d`, for when
    /// the content moves under the drag (an item above it collapses).
    pub fn shift(&mut self, d: f32) {
        if let Some((_, from)) = &mut self.start {
            *from += d;
        }
        if let Some(f) = &mut self.fling {
            f.from += d;
        }
    }

    /// A press is down (a tap or a drag in progress).
    pub fn pressed(&self) -> bool {
        self.start.is_some()
    }

    /// A fling started on release and hasn't ended or been stopped.
    pub fn flinging(&self) -> bool {
        self.fling.is_some()
    }

    /// Offset at `now` of a running fling, clamped to `0..=max`; the fling
    /// ends at an edge or once it's slow. Keep painting while it's `Some`.
    pub fn fling(&mut self, now: Instant, max: f32) -> Option<f32> {
        self.fling_to(now, max).map(|(offset, _)| offset)
    }

    /// Px/s the last [`up`](Self::up) let go at, or 0.
    pub(crate) fn speed(&self) -> f32 {
        self.fling.map_or(0.0, |f| f.v)
    }

    /// As [`fling`](Self::fling), and when and how fast it ran into an edge.
    pub(crate) fn fling_to(&mut self, now: Instant, max: f32) -> Option<(f32, Option<Hit>)> {
        let f = self.fling?;
        let t = now.saturating_duration_since(f.start).as_secs_f32();
        let decay = (-t / FRICTION_TAU).exp();
        let free = f.from + f.v * FRICTION_TAU * (1.0 - decay);
        let offset = free.clamp(0.0, max.max(0.0));
        if offset != free || (f.v * decay).abs() <= STOP_SPEED {
            self.fling = None;
        }
        // The speed left where the edge was, not at this frame.
        let hit = (offset != free).then(|| {
            let v = f.v - (offset - f.from) / FRICTION_TAU;
            let t = -FRICTION_TAU * (v / f.v).clamp(1e-6, 1.0).ln();
            (f.start + Duration::from_secs_f32(t), v)
        });
        Some((offset, hit))
    }
}

/// When a fling reached an edge, and its speed there, px/s.
pub(crate) type Hit = (Instant, f32);

/// How fast a bounce springs back, 1/s: it is over in about half a second.
const SPRING: f32 = 12.0;
/// A faster hit bounces no further.
const MAX_HIT: f32 = 2500.0;

/// Content past its end, springing back without swinging over.
#[derive(Clone, Copy)]
pub(crate) struct Bounce {
    start: Instant,
    from: f32,
    v: f32,
}

impl Bounce {
    /// From `from` px past the end, moving at `v` px/s.
    pub fn new(start: Instant, from: f32, v: f32) -> Self {
        let v = v.clamp(-MAX_HIT, MAX_HIT);
        Bounce { start, from, v }
    }

    /// Px past the end at `now`; `None` once it is back.
    pub fn at(&self, now: Instant) -> Option<f32> {
        let motion = crate::anim::paced(Duration::from_secs(1)).as_secs_f32();
        if motion <= 0.0 {
            return None;
        }
        let t = now.saturating_duration_since(self.start).as_secs_f32() / motion;
        let x = (self.from + (self.v + SPRING * self.from) * t) * (-SPRING * t).exp();
        (t < 1.0 / SPRING || x.abs() > 0.3).then_some(x)
    }
}

/// How far content follows a finger `past` px beyond its end, less and less,
/// in a box `view` long.
pub(crate) fn resist(past: f32, view: f32) -> f32 {
    let view = view.max(1.0);
    past.signum() * view * (1.0 - 1.0 / (past.abs() * 0.55 / view + 1.0))
}

/// The finger's way for content shown `over` px beyond its end; undoes [`resist`].
pub(crate) fn resisted(over: f32, view: f32) -> f32 {
    let view = view.max(1.0);
    let part = (over.abs() / view).min(0.95);
    over.signum() * view * (1.0 / (1.0 - part) - 1.0) / 0.55
}

/// Px/s of the pointer over the samples within [`VELOCITY_WINDOW`] of `now`.
fn velocity(samples: &[(Instant, f32)], now: Instant) -> f32 {
    let mut recent = samples
        .iter()
        .filter(|(t, _)| now.saturating_duration_since(*t) <= VELOCITY_WINDOW);
    let (Some((t0, p0)), Some((t1, p1))) = (recent.next(), recent.next_back()) else {
        return 0.0;
    };
    let dt = t1.saturating_duration_since(*t0).as_secs_f32();
    if dt > 0.0 { (p1 - p0) / dt } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slop_then_follow_then_fling_to_the_edge() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut d = Drag::default();
        d.down(100.0, 40.0, at(0));
        assert_eq!(d.moved(104.0, at(10)), None, "within slop: still a tap");
        assert_eq!(d.moved(90.0, at(20)), Some(50.0));
        d.shift(-10.0);
        assert_eq!(d.moved(90.0, at(30)), Some(40.0));
        d.shift(10.0);
        // 60 px up in 40 ms: a fast fling towards larger offsets.
        assert_eq!(d.moved(40.0, at(60)), Some(100.0));
        assert!(d.up(40.0, 100.0, at(60)));
        let mid = d.fling(at(100), 1000.0).unwrap();
        assert!(mid > 100.0, "{mid}");
        assert_eq!(d.fling(at(2000), 300.0), Some(300.0), "stops at the edge");
        assert_eq!(d.fling(at(2016), 300.0), None);
    }

    #[test]
    fn a_bounce_goes_past_the_end_and_comes_back() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let b = Bounce::new(at(0), 0.0, 1200.0);
        let peak = (0..100)
            .filter_map(|i| b.at(at(10 * i)))
            .fold(0.0, f32::max);
        assert!((30.0..45.0).contains(&peak), "{peak}");
        assert!((0..100).filter_map(|i| b.at(at(10 * i))).all(|x| x >= 0.0));
        assert_eq!(b.at(at(1000)), None);
        for x in [-80.0, -3.0, 5.0, 60.0] {
            assert!((resist(resisted(x, 200.0), 200.0) - x).abs() < 0.01);
        }
        assert!(resist(1e6, 200.0) < 200.0);

        // A fling's hit is timed where the edge was, however late the frame.
        let hit = |ms| {
            let mut d = Drag::default();
            d.down(100.0, 0.0, at(0));
            d.moved(50.0, at(40));
            d.up(50.0, 50.0, at(40));
            d.fling_to(at(ms), 200.0).unwrap().1.unwrap()
        };
        let ((t, v), (late, w)) = (hit(400), hit(3000));
        assert_eq!((t, v), (late, w));
        assert!(t > at(40) && t < at(400) && v > 0.0 && v < 1250.0);
    }

    #[test]
    fn tap_and_paused_drag_dont_fling() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut d = Drag::default();
        d.down(0.0, 0.0, at(0));
        assert!(d.pressed());
        assert!(!d.up(0.0, 0.0, at(50)), "a tap");
        assert!(!d.pressed());
        d.down(0.0, 0.0, at(100));
        d.moved(-80.0, at(120));
        // Held still for longer than the velocity window before lifting.
        assert!(d.up(-80.0, 80.0, at(400)));
        assert!(!d.flinging());
    }
}
