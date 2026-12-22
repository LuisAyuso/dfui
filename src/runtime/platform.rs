//! For backends that run dfui on a platform of their own, as
//! `dfui-android-glue` does on Android: the backend owns the event loop and
//! the window, and feeds both to a [`Driver`].

use web_time::Instant;
use winit::event::TouchPhase;
use winit::keyboard::{Key, ModifiersState};

pub use crate::render::Host;

use super::Runtime;
use super::task::{self, LoopWaker};
use crate::App;
use crate::render::Renderer;
use crate::widget::Event;

/// A dfui app driven by a backend's event loop. Each pass the loop sleeps
/// until [`due`](Self::due), forwards what happened, calls
/// [`woken`](Self::woken), and [`paint`](Self::paint)s once its window asked
/// for a redraw.
pub struct Driver<A: App> {
    rt: Runtime<A>,
}

impl<A: App> Driver<A> {
    /// `wake` makes the backend's loop run a pass, from any thread.
    pub fn new(app: A, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let mut rt = Runtime::new(app);
        let w = LoopWaker::new(wake);
        rt.waker = w.clone().into();
        rt.loop_waker = Some(w);
        rt.drive();
        Driver { rt }
    }

    pub fn app(&self) -> &A {
        &self.rt.app
    }

    /// Starts drawing into `window`; the GPU setup may finish in a later
    /// [`woken`](Self::woken).
    pub fn attach(&mut self, instance: wgpu::Instance, window: Box<dyn Host>) {
        let r = Renderer::new(instance, window, self.rt.app.hdr());
        self.rt.pending_renderer = Some(Box::pin(r));
        self.rt.poll_renderer();
    }

    /// Drops the window's surface; call it before the window goes away.
    pub fn detach(&mut self) {
        self.rt.renderer = None;
        self.rt.pending_renderer = None;
    }

    /// Whether a window is attached and ready to paint.
    pub fn attached(&self) -> bool {
        self.rt.renderer.is_some()
    }

    /// When the loop must run again without an event, firing timers that are
    /// due and asking for a redraw when an animation frame is.
    pub fn due(&mut self) -> Option<Instant> {
        let now = Instant::now();
        if self.rt.next_frame.is_some_and(|t| now >= t) {
            self.rt.next_frame = None;
            self.rt.request_redraw();
        }
        let timer = task::fire_timers(now);
        self.rt.next_frame.into_iter().chain(timer).min()
    }

    /// The window's new size, physical px.
    pub fn resized(&mut self, w: u32, h: u32) {
        self.rt.resized(w, h);
    }

    /// [`Host::insets`] changed.
    pub fn insets_changed(&mut self) {
        self.rt.update_insets();
        self.rt.redraw();
    }

    /// A finger at `(x, y)`, physical px.
    pub fn touch(&mut self, id: u64, phase: TouchPhase, x: f32, y: f32) {
        let s = self.rt.scale();
        self.rt.touch(id, phase, x / s, y / s);
    }

    /// A key press; `text` is what it types, if anything.
    pub fn key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) {
        self.flush_input();
        self.rt.mods = mods;
        self.rt.key_pressed(key, text);
    }

    /// Sends an event in logical px; returns whether a widget stopped it.
    pub fn event(&mut self, ev: Event) -> bool {
        self.rt.dispatch(ev)
    }

    /// Dispatches coalesced pointer moves; call once a pass, after input.
    pub fn flush_input(&mut self) {
        self.rt.flush_input();
    }

    /// Runs what the waker given to [`new`](Self::new) woke; cheap when nothing was.
    pub fn woken(&mut self) {
        if self.rt.loop_waker.as_ref().is_some_and(|w| w.pending()) {
            self.rt.woken();
        }
    }

    /// Draws a frame into the attached window.
    pub fn paint(&mut self) {
        self.rt.paint();
    }
}
