use std::time::Duration;

use web_time::Instant;

use crate::App;
use crate::render::{Offscreen, Pixels, Rect, Scene, damage, render_offscreen};
use crate::text::Text;
use crate::widget::Event;

use super::{Runtime, task};

/// CPU side of frames for benchmarks and golden tests: rebuild, layout, paint
/// and damage diff, through the real runtime but without a window, on a
/// virtual clock that only moves through `advance` and `settle`.
#[doc(hidden)]
pub struct Bench<A: App>(Runtime<A>);

impl<A: App> Bench<A> {
    pub fn new(app: A, viewport: (f32, f32)) -> Self {
        task::set_clock(Some(Instant::now()));
        let mut rt = Runtime::new(app);
        rt.viewport = viewport;
        rt.relayout();
        let mut b = Bench(rt);
        b.frame();
        b
    }

    /// One full CPU frame as after a state change; returns the instance count.
    pub fn frame(&mut self) -> usize {
        let rt = &mut self.0;
        rt.set_root(rt.app.view());
        rt.relayout();
        // New tasks get their first poll, as a window gives them after a rebuild.
        rt.drive();
        self.paint()
    }

    /// Changes the app, then one full CPU frame.
    pub fn update(&mut self, f: impl FnOnce(&mut A)) -> usize {
        f(&mut self.0.app);
        self.frame()
    }

    /// Paint and damage diff, as after an event that kept the tree, plus the
    /// rebuild a widget asked for while painting (a list scrolled past its rows).
    pub fn paint(&mut self) -> usize {
        let rt = &mut self.0;
        let (scene, spans) = rt.scene(&mut false);
        rt.rebuild_if_due();
        if let Some((ps, pn)) = &rt.prev {
            std::hint::black_box(damage(ps, pn, &scene, &spans));
        }
        let n = scene.len();
        rt.prev = Some((scene, spans));
        n
    }

    /// A window resize to `viewport` (logical px): layout and paint, and a
    /// rebuild if a view read [`window_size`](crate::window_size).
    pub fn resize(&mut self, viewport: (f32, f32)) -> usize {
        self.0.viewport = viewport;
        self.0.relayout();
        self.paint()
    }

    pub fn event(&mut self, ev: Event) {
        self.0.dispatch(ev);
    }

    /// Moves the clock forward by `d`, through every frame, wake and timer
    /// due on the way, as a window would.
    pub fn advance(&mut self, d: Duration) {
        let end = task::now() + d;
        while let Some(t) = self.next_event().filter(|&t| t < end) {
            self.step_to(t);
        }
        self.step_to(end);
    }

    /// Advances until no frame, wake or timer is pending and `blocking` work
    /// the app started has finished, waiting for that work in real time.
    pub fn settle(&mut self) {
        let (mut frames, give_up) = (0, std::time::Instant::now() + Duration::from_secs(30));
        // Tasks woken since the last step, e.g. by a `Notifier`, run first.
        self.0.woken();
        loop {
            match self.next_event() {
                Some(t) => {
                    frames += 1;
                    assert!(frames < 10_000, "still animating after 10000 frames");
                    self.step_to(t);
                }
                None if crate::source::running() => {
                    assert!(
                        std::time::Instant::now() < give_up,
                        "blocking work still running after 30 s"
                    );
                    std::thread::sleep(Duration::from_millis(1));
                    self.0.woken();
                }
                None => return,
            }
        }
    }

    /// Paints, then returns when the next frame (60 Hz while animating), wake or timer is due.
    fn next_event(&mut self) -> Option<Instant> {
        let mut frame = false;
        self.0.scene(&mut frame);
        self.0.rebuild_if_due();
        let now = task::now();
        match frame {
            true => Some(now + Duration::from_micros(16_667)),
            false => self.0.wake.into_iter().chain(task::fire_timers(now)).min(),
        }
    }

    fn step_to(&mut self, t: Instant) {
        task::set_clock(Some(t));
        task::fire_timers(t);
        self.0.woken();
        self.0.fire_timers();
        self.0.reposition();
    }

    /// The current frame as a [`GpuBench`] at `scale` physical px per
    /// logical px, e.g. once [`Bench::settle`] has let content stream in.
    pub fn gpu(mut self, scale: f32) -> GpuBench {
        let rt = &mut self.0;
        let size = (
            (rt.viewport.0 * scale).round() as u32,
            (rt.viewport.1 * scale).round() as u32,
        );
        let (scene, _) = rt.scene(&mut false);
        GpuBench::ready(scene, std::mem::take(&mut rt.text), size, scale)
    }

    /// Renders the current frame offscreen at `scale` physical px per logical px.
    pub fn shot(&mut self, scale: f32) -> Pixels {
        let rt = &mut self.0;
        let size = (
            (rt.viewport.0 * scale).round() as u32,
            (rt.viewport.1 * scale).round() as u32,
        );
        let (scene, _) = rt.scene(&mut false);
        render_offscreen(&[(&scene, None)], &mut rt.text, size, scale)
    }
}

/// GPU side of frames for benchmarks: one scene of `app`, drawn offscreen at
/// `size` physical pixels, timed with GPU timestamps where available.
#[doc(hidden)]
pub struct GpuBench {
    scene: Scene,
    text: Text,
    off: Offscreen,
    scale: f32,
}

impl GpuBench {
    pub fn new<A: App>(app: A, size: (u32, u32), scale: f32) -> Self {
        let mut rt = Runtime::new(app);
        rt.viewport = (size.0 as f32 / scale, size.1 as f32 / scale);
        rt.relayout();
        let (scene, _) = rt.scene(&mut false);
        Self::ready(scene, rt.text, size, scale)
    }

    fn ready(scene: Scene, text: Text, size: (u32, u32), scale: f32) -> Self {
        let mut g = GpuBench {
            scene,
            text,
            off: Offscreen::new(size),
            scale,
        };
        // Builds and uploads glyph outlines before anything is timed.
        g.draw(None);
        g
    }

    /// Redraws everything, or only `damage` (logical px) as a partial frame.
    pub fn draw(&mut self, damage: Option<Rect>) -> Duration {
        let s = self.scale;
        let scissor = damage.map(|d| {
            let px = |v: f32| (v * s).round() as u32;
            [px(d.x), px(d.y), px(d.w).max(1), px(d.h).max(1)]
        });
        self.off.timed_draw(&self.scene, &mut self.text, s, scissor)
    }
}

/// Renders `app` offscreen at `size` physical pixels, e.g. for golden tests,
/// after two seconds on a virtual clock: ready builders have resolved and
/// animations come to rest. Work on real threads (`blocking`) isn't waited for.
pub fn snapshot<A: App>(app: A, size: (u32, u32), scale: f32) -> Pixels {
    let mut b = Bench::new(app, (size.0 as f32 / scale, size.1 as f32 / scale));
    b.advance(Duration::from_secs(2));
    let p = b.shot(scale);
    task::set_clock(None);
    p
}
