//! A dfui app inside someone else's frame loop and renderer, e.g. a game's HUD.

use std::sync::Arc;

use web_time::Instant;

use winit::event::WindowEvent;

use super::task::{self, LoopWaker};
use super::{Runtime, pointer_at};
use crate::App;
use crate::render::{Embed, Scene, Spans, damage};
use crate::widget::Event;

/// A dfui app drawn into the host's texture with the host's wgpu device: the
/// host forwards window events and records [`render`](Self::render) once a
/// frame. Where the app's background is transparent it draws an overlay,
/// with straight (not premultiplied) alpha.
pub struct Embedded<A: App> {
    rt: Runtime<A>,
    gpu: Embed,
    wake: Arc<LoopWaker>,
    scale: f32,
    /// What each node painted last frame, in paint order.
    spans: Spans,
    /// The last frame rendered, to tell whether the next one differs.
    drawn: Option<Scene>,
    /// Built by `update` and not rendered yet.
    built: Option<(Scene, Spans)>,
    /// Whether the built frame animates, so the next is due at once.
    animating: bool,
    /// The next timer of a task, a widget or a timed frame.
    due: Option<Instant>,
}

impl<A: App> Embedded<A> {
    /// `size` is physical px and `format` the format of the views given to `render`.
    pub fn new(
        app: A,
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        scale: f32,
    ) -> Self {
        let mut rt = Runtime::new(app);
        let wake = LoopWaker::new(|| {});
        rt.waker = wake.clone().into();
        rt.loop_waker = Some(wake.clone());
        rt.viewport = (size.0 as f32 / scale, size.1 as f32 / scale);
        rt.drive();
        rt.relayout();
        Embedded {
            rt,
            gpu: Embed::new(device, queue, format, size),
            wake,
            scale,
            spans: Vec::new(),
            drawn: None,
            built: None,
            animating: false,
            due: None,
        }
    }

    /// Physical px, and physical px per logical px.
    pub fn resize(&mut self, size: (u32, u32), scale: f32) {
        self.scale = scale;
        self.gpu.resize(size);
        self.rt.viewport = (size.0 as f32 / scale, size.1 as f32 / scale);
        self.rt.relayout();
        self.drawn = None;
    }

    /// Returns whether the UI took the event, so the host should ignore it:
    /// the pointer is over something the UI drew or captured by it, or a
    /// widget has keyboard focus.
    pub fn window_event(&mut self, event: WindowEvent) -> bool {
        let s = self.scale;
        let touch = match &event {
            WindowEvent::Touch(t) => Some((t.location.x as f32 / s, t.location.y as f32 / s)),
            _ => None,
        };
        let pointer = touch.is_some()
            || matches!(
                event,
                WindowEvent::CursorMoved { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::PinchGesture { .. }
            );
        let took = self.rt.input(event, s);
        self.rt.flush_input();
        took || pointer && self.over_ui(touch.unwrap_or(self.rt.cursor))
    }

    /// Sends an event in logical px; returns whether the UI took it, as
    /// [`window_event`](Self::window_event) does.
    pub fn event(&mut self, ev: Event) -> bool {
        let at = pointer_at(&ev);
        self.rt.dispatch(ev) || self.rt.captured.is_some() || at.is_some_and(|p| self.over_ui(p))
    }

    /// Whether a node that painted last frame covers `(x, y)`, logical px.
    fn over_ui(&self, (x, y): (f32, f32)) -> bool {
        let rt = &self.rt;
        rt.order.iter().zip(&self.spans).any(|(&i, (id, r))| {
            let Some(p) = rt.placed.get(i) else {
                return false;
            };
            rt.ids.get(i) == Some(id)
                && !r.is_empty()
                && p.rect.contains(x, y)
                && p.clip.contains(x, y)
        })
    }

    /// Changes the app, e.g. with new game state, and rebuilds the view.
    pub fn app(&mut self, f: impl FnOnce(&mut A)) {
        f(&mut self.rt.app);
        self.rt.rebuild();
        self.rt.drive();
        self.rt.relayout();
    }

    /// Runs due timers and woken tasks and builds the next frame; returns
    /// whether it differs from the last one rendered. A host that draws only
    /// on change calls this and skips [`render`](Self::render) when false.
    pub fn update(&mut self) -> bool {
        let timer = task::fire_timers(task::now());
        if self.wake.pending() {
            self.rt.woken();
        }
        self.rt.fire_timers();
        let mut animating = false;
        let (scene, spans) = self.rt.scene(&mut animating);
        self.rt.rebuild_if_due();
        let changed = self
            .drawn
            .as_ref()
            .is_none_or(|old| damage(old, &self.spans, &scene, &spans).is_some());
        self.animating = animating;
        self.due = [timer, self.rt.wake].into_iter().flatten().min();
        self.built = Some((scene, spans));
        changed
    }

    /// When the app next needs [`update`](Self::update): now while it
    /// animates, at a timer, or `None` until the next event.
    pub fn next_frame(&self) -> Option<Instant> {
        if self.animating {
            return Some(Instant::now());
        }
        self.due
    }

    /// Records the frame [`update`](Self::update) built into `enc`, building
    /// one first if it didn't. The target must have the size and format given
    /// earlier.
    pub fn render(&mut self, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        if self.built.is_none() {
            self.update();
        }
        let (scene, spans) = self.built.take().expect("update builds a frame");
        self.gpu
            .render(enc, target, &scene, &mut self.rt.text, self.scale);
        self.spans = spans;
        self.drawn = Some(scene);
    }
}
