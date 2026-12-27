use crate::idmap::{IdMap, IdSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use web_time::Instant;
use winit::event::TouchPhase;
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};

use crate::App;
use crate::layout::{
    Insets, Kind, Layout, Measured, Node, Placed, TypeMap, flatten, flatten_at, links, order,
    place, subtree_bounds, walk, walk_some, walk_to,
};
use crate::render::{Color, Outcome, Rect, Renderer, Scene, Spans, damage};
use crate::text::Text;
use crate::widget::{Element, Event, EventCx, Key, Keyboard, PaintCx, State};
use task::{LoopWaker, Tasks};

mod bench;
mod clipboard;
mod edit_menu;
pub use edit_menu::{EditItem, EditMenu, MenuLayout};
#[cfg(not(target_arch = "wasm32"))]
mod embed;
mod focus;
#[cfg(not(target_arch = "wasm32"))]
pub mod platform;
// TIMERS is already const; clippy misfires on Android's thread_local expansion.
#[allow(clippy::missing_const_for_thread_local)]
pub(crate) mod task;
// Already const; clippy misfires on Android's thread_local expansion.
#[allow(clippy::missing_const_for_thread_local)]
mod insets_cell {
    use super::Insets;
    thread_local! {
        pub(super) static INSETS: std::cell::Cell<Insets> = const { std::cell::Cell::new([0.0; 4]) };
        pub(super) static QUIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        pub(super) static WINDOW: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
        /// Whether a build read `WINDOW` since the last full rebuild.
        pub(super) static WINDOW_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        pub(super) static FULLSCREEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
}
use insets_cell::{FULLSCREEN, INSETS, QUIT, WINDOW, WINDOW_READ};

/// Closes the app once the current event or update is handled, as closing the
/// window does: the event loop ends and [`run`](crate::run) returns, so values
/// it owns are dropped, unlike `std::process::exit`. Call it on the UI thread,
/// from an event handler or an update; elsewhere, notify the UI and call it there.
/// On the web it stops the UI; on Android it ends the event loop.
pub fn quit() {
    QUIT.set(true);
}

/// Whether [`quit`] was called since the last check; clears it.
pub(crate) fn quit_requested() -> bool {
    QUIT.replace(false)
}

/// Whether the desktop window is fullscreen now; views rebuild when it
/// changes, from [`App::fullscreen`] or the window manager. Always false on
/// the web and Android.
pub fn fullscreen() -> bool {
    FULLSCREEN.get()
}

/// The system bars' insets over the window, logical px: top, right, bottom,
/// left. The root view is already padded by them, so only content under the
/// bars, in a [`Layer::Screen`](crate::Layer::Screen) layer such as
/// [`backdrop`](crate::widgets::backdrop) for an edge-to-edge app, pads
/// itself by them; views rebuild when they change.
pub fn insets() -> [f32; 4] {
    INSETS.get()
}

/// The window's size, logical px, for a view that changes with it, e.g. one
/// page in portrait and two in landscape. Reading it while building makes
/// the app rebuild when the window is resized.
pub fn window_size() -> (f32, f32) {
    WINDOW_READ.set(true);
    WINDOW.get()
}

/// Tells the user why there's no UI, in the page on the web; elsewhere exits.
#[cfg(target_arch = "wasm32")]
pub(crate) fn startup_failed(reason: &str) -> ! {
    if let Some(body) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.body())
    {
        body.set_text_content(Some(&format!("This page needs WebGPU. {reason}")));
    }
    wasm_bindgen::throw_str(reason)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn startup_failed(reason: &str) -> ! {
    log::error!("{reason}");
    eprintln!("dfui: {reason}");
    std::process::exit(1)
}

#[cfg(test)]
mod audit;
#[cfg(test)]
mod scrollbar_tests;
#[cfg(test)]
mod stress;
#[cfg(test)]
mod tests;
mod winit_app;

pub use bench::{Bench, GpuBench};
use clipboard::Clipboard;
#[cfg(not(target_arch = "wasm32"))]
pub use embed::Embedded;

type PendingRenderer = Pin<Box<dyn Future<Output = Result<Renderer, String>>>>;

pub(crate) struct Runtime<A: App> {
    app: A,
    root: Element,
    /// Pre-order ids of `root`, so frames that keep the tree skip [`flatten`].
    ids: Vec<u64>,
    /// Paint order of `ids`' indices; layers last.
    order: Vec<usize>,
    /// Per index: one past its last descendant, and its place in `order`.
    ends: Vec<usize>,
    /// Parent and place among its children of each node, for `walk_to`.
    links: Vec<(u32, u32)>,
    rank: Vec<usize>,
    /// Indices of layer widgets.
    layers: Vec<usize>,
    /// Per index: what placement reads from the widget.
    kinds: Vec<Kind>,
    states: IdMap<State>,
    tasks: Tasks,
    /// Wakes the event loop when a task can progress; a no-op without one.
    waker: Waker,
    loop_waker: Option<Arc<LoopWaker>>,
    /// What the window was last told; the user or desktop may change it since.
    fullscreen: bool,
    text: Text,
    layout: Layout,
    /// Taffy's last result; reused until the tree or viewport changes.
    measured: Vec<Measured>,
    types: TypeMap,
    placed: Vec<Placed>,
    captured: Option<u64>,
    /// Nodes (index, id) under the last pointer event and under the press
    /// in progress: they get the next pointer events too, so they see the
    /// pointer leave and keep tracking a drag.
    hovered: Vec<(usize, u64)>,
    pressed: Vec<(usize, u64)>,
    /// Last painted frame, diffed against the next one for damage.
    prev: Option<(Scene, Spans)>,
    /// Animation frame due after an idle one; idle frames don't block on
    /// vsync, so they're paced by this timer instead.
    next_frame: Option<Instant>,
    /// Earliest `request_frame_at` from the last paint.
    wake: Option<Instant>,
    /// Frames asked for by events ([`EventCx::request_frame_at`]), kept until due.
    event_wake: Option<Instant>,
    heroes: crate::hero::Heroes,
    /// Times widgets asked for with `wake_at`, by node id.
    timers: Vec<(Instant, u64)>,
    /// The node an `Event::Timer` or `Event::Blur` being dispatched is for.
    sole: Option<u64>,
    /// A widget asked for placement to rerun before the next paint.
    place: bool,
    /// The whole tree rebuilds after the next paint.
    rebuild_due: bool,
    /// Nodes whose state changed: their subtrees rebuild.
    dirty: Vec<u64>,
    /// Ids of the subtrees rebuilt since the last layout, whose styles it
    /// checks; `None` checks every node.
    stale: Option<Vec<u64>>,
    /// Hidden windows don't animate; presents would be throttled anyway.
    occluded: bool,
    /// [`App::zoom`] as last applied.
    zoom: f32,
    focused: Option<u64>,
    /// The focused widget takes typing, so character keys arrive as text.
    typing: bool,
    /// It takes line breaks too.
    multiline: bool,
    /// Focus came from the keyboard, so the ring shows.
    focus_visible: bool,
    ring: focus::Ring,
    /// The focused text field's caret in the last frame, physical px, and
    /// what the window was last told of it.
    ime_area: Option<Rect>,
    ime_shown: Option<Rect>,
    /// A text field's open cut, copy and paste bar.
    menu: Option<edit_menu::Menu>,
    /// The last press came from a mouse rather than a finger.
    mouse: bool,
    mods: ModifiersState,
    instance: Option<wgpu::Instance>,
    renderer: Option<Renderer>,
    /// GPU setup started in `resumed`; polled like a task until it resolves.
    pending_renderer: Option<PendingRenderer>,
    viewport: (f32, f32),
    cursor: (f32, f32),
    /// Wheel deltas, a pointer move and finger moves not yet dispatched: each
    /// is sent once per loop pass, not per event, so input can't queue up.
    wheel: Option<(f32, f32)>,
    moved: bool,
    /// The window's latest size, physical px, applied once per loop pass.
    resize: Option<(u32, u32)>,
    /// Debug builds: nodes checked for a `scroll` without `scrolls`, and the
    /// first one found.
    #[cfg(debug_assertions)]
    unscrolled: (crate::idmap::IdSet, Option<u64>),
    /// The fingers' spread when the pending finger moves began.
    touch_moved: Option<Option<f32>>,
    /// Fingers down, by id, at most two.
    fingers: Vec<(u64, (f32, f32))>,
    /// Added to the fingers' midpoint so the pointer doesn't jump when one
    /// lands or lifts.
    finger_shift: (f32, f32),
    /// The touch under way has had two fingers, so it can't end in a tap.
    two_fingers: bool,
    clipboard: Clipboard,
    stats: Stats,
    insets: Insets,
    /// Keyboard requests, since tests have no window to send them to.
    #[cfg(test)]
    ime_requests: Vec<Option<Keyboard>>,
}

/// Rolling frame timings, logged every couple of seconds. The maxima show
/// hitches that the averages hide.
struct Stats {
    since: Instant,
    frames: u32,
    cpu: Duration,
    cpu_max: Duration,
    gpu_max: Option<f32>,
}

impl Default for Stats {
    fn default() -> Self {
        Stats {
            since: Instant::now(),
            frames: 0,
            cpu: Duration::ZERO,
            cpu_max: Duration::ZERO,
            gpu_max: None,
        }
    }
}

impl Stats {
    fn frame(&mut self, cpu: Duration, gpu_ms: Option<f32>, instances: usize) {
        self.frames += 1;
        self.cpu += cpu;
        self.cpu_max = self.cpu_max.max(cpu);
        if let Some(g) = gpu_ms {
            self.gpu_max = Some(self.gpu_max.map_or(g, |m| m.max(g)));
        }
        let window = self.since.elapsed();
        if window >= Duration::from_secs(2) {
            log::info!(
                "fps {:.1}  cpu {:.2}ms (max {:.2}ms)  gpu {} (max {})  instances {instances}",
                self.frames as f32 / window.as_secs_f32(),
                self.cpu.as_secs_f32() * 1e3 / self.frames as f32,
                self.cpu_max.as_secs_f32() * 1e3,
                gpu_ms.map_or("n/a".into(), |g| format!("{g:.2}ms")),
                self.gpu_max.map_or("n/a".into(), |g| format!("{g:.2}ms")),
            );
            *self = Stats::default();
        }
    }
}

impl<A: App> Runtime<A> {
    pub fn new(app: A) -> Self {
        let root = app.view();
        let mut states = IdMap::default();
        let mut tasks = Tasks::default();
        let f = flat_ids(&root, &mut states, &mut tasks);
        Runtime {
            app,
            root,
            ids: f.ids,
            order: f.order,
            ends: f.ends,
            links: f.links,
            rank: f.rank,
            layers: f.layers,
            kinds: f.kinds,
            states,
            tasks,
            waker: Waker::noop().clone(),
            loop_waker: None,
            fullscreen: false,
            text: Text::default(),
            layout: Layout::default(),
            measured: Vec::new(),
            types: TypeMap::default(),
            placed: Vec::new(),
            captured: None,
            hovered: Vec::new(),
            pressed: Vec::new(),
            prev: None,
            next_frame: None,
            wake: None,
            event_wake: None,
            heroes: Default::default(),
            timers: Vec::new(),
            sole: None,
            place: false,
            rebuild_due: false,
            dirty: Vec::new(),
            stale: None,
            occluded: false,
            zoom: 1.0,
            focused: None,
            typing: false,
            multiline: false,
            focus_visible: false,
            ring: focus::Ring::default(),
            ime_area: None,
            ime_shown: None,
            menu: None,
            mouse: false,
            #[cfg(test)]
            ime_requests: Vec::new(),
            mods: ModifiersState::empty(),
            instance: None,
            renderer: None,
            pending_renderer: None,
            viewport: (0.0, 0.0),
            cursor: (0.0, 0.0),
            wheel: None,
            moved: false,
            resize: None,
            #[cfg(debug_assertions)]
            unscrolled: Default::default(),
            touch_moved: None,
            fingers: Vec::new(),
            finger_shift: (0.0, 0.0),
            two_fingers: false,
            clipboard: Clipboard::default(),
            stats: Stats::default(),
            insets: [0.0; 4],
        }
    }

    fn now(&self) -> Instant {
        task::now()
    }

    fn scale(&self) -> f32 {
        self.renderer
            .as_ref()
            .map_or(1.0, |r| r.window().scale() * self.zoom)
    }

    /// Replaces the whole tree; `ids` always matches `root`.
    fn set_root(&mut self, root: Element) {
        self.root = root;
        let f = flat_ids(&self.root, &mut self.states, &mut self.tasks);
        self.set_flat(f);
        self.stale = None;
    }

    fn set_flat(&mut self, f: Flat) {
        (self.ids, self.order, self.ends, self.rank, self.layers) =
            (f.ids, f.order, f.ends, f.rank, f.layers);
        self.links = f.links;
        self.kinds = f.kinds;
    }

    /// Rebuilds the tree from `view`, dropping state and tasks of removed nodes.
    fn rebuild(&mut self) {
        self.dirty.clear();
        self.set_root(self.app.view());
        let live: IdSet = self.ids.iter().copied().collect();
        self.states.retain(|id, _| live.contains(id));
        self.tasks.retain(|id, _| live.contains(id));
        if self.focused.is_some_and(|id| !live.contains(&id)) {
            self.set_focus(None);
        }
    }

    /// Rebuilds the subtrees of the `dirty` nodes from their state. The rest
    /// of the tree only reads state it owns, so it stays as built.
    fn rebuild_dirty(&mut self) {
        let dirty: IdSet = self.dirty.drain(..).collect();
        if dirty.is_empty() {
            return;
        }
        // The outermost dirty nodes: rebuilding them rebuilds what's inside.
        let (mut at, mut found, mut inside) = (Vec::new(), IdSet::default(), 0);
        for (i, id) in self.ids.iter().enumerate() {
            if dirty.contains(id) {
                found.insert(*id);
                if i >= inside {
                    at.push(i);
                    inside = self.ends[i];
                }
            }
        }
        // A handler may have written the state of a node that is gone.
        for id in dirty.difference(&found) {
            self.states.remove(id);
        }
        let roots: Vec<u64> = at.iter().map(|&i| self.ids[i]).collect();
        // Back to front, so the indices still to do keep their place.
        for &i in at.iter().rev() {
            if !self.rebuild_at(i) {
                return self.rebuild();
            }
        }
        let f = flat_from(
            std::mem::take(&mut self.ids),
            std::mem::take(&mut self.ends),
            std::mem::take(&mut self.layers),
            std::mem::take(&mut self.kinds),
        );
        self.set_flat(f);
        if let Some(s) = &mut self.stale {
            s.extend(roots);
        }
        if self.focused.is_some_and(|id| !self.ids.contains(&id)) {
            self.set_focus(None);
        }
    }

    /// Rebuilds the subtree at index `i` and splices its ids in; false when a
    /// widget on the way has no `children_mut`.
    fn rebuild_at(&mut self, i: usize) -> bool {
        let mut path = Vec::new();
        let mut j = 0;
        while j != i {
            let (mut c, mut slot) = (j + 1, 0);
            while self.ends[c] <= i {
                c = self.ends[c];
                slot += 1;
            }
            path.push(slot);
            j = c;
        }
        let mut e = &mut self.root;
        for &s in &path {
            match e.widget.children_mut().get_mut(s) {
                Some(c) => e = c,
                None => return false,
            }
        }
        e.widget.unexpand();
        let mut provided = Vec::new();
        let mut e = &self.root;
        for &s in &path {
            provided.extend(e.widget.provide());
            e = &e.widget.children()[s];
        }
        let end = self.ends[i];
        let nodes = flatten_at(e, self.ids[i], provided, &mut self.states, &mut self.tasks);
        let new: Vec<u64> = nodes.iter().map(|n| n.id).collect();
        // Ends after the subtree, and those of its ancestors, move by its change in size.
        let shift = |e: &mut usize| *e = *e + nodes.len() - (end - i);
        self.ends[..i]
            .iter_mut()
            .filter(|e| **e >= end)
            .for_each(shift);
        self.ends[end..].iter_mut().for_each(shift);
        self.ends.splice(i..end, nodes.iter().map(|n| n.end + i));
        self.layers.retain(|&l| l < i || l >= end);
        self.layers
            .iter_mut()
            .filter(|l| **l >= end)
            .for_each(shift);
        self.layers.extend(
            (0..nodes.len())
                .filter(|&k| nodes[k].w.layer().is_some())
                .map(|k| k + i),
        );
        self.layers.sort_unstable();
        let keep: IdSet = new.iter().copied().collect();
        for id in &self.ids[i..end] {
            if !keep.contains(id) {
                self.states.remove(id);
                self.tasks.remove(id);
            }
        }
        self.layout.splice(i..end, new.len());
        self.ids.splice(i..end, new);
        self.kinds
            .splice(i..end, nodes.iter().map(|n| Kind::of(n.w)));
        true
    }

    /// Runs the rebuilds asked for while painting.
    fn rebuild_if_due(&mut self) {
        let full = std::mem::take(&mut self.rebuild_due);
        if full || !self.dirty.is_empty() {
            match full {
                true => self.rebuild(),
                false => self.rebuild_dirty(),
            }
            self.drive();
            self.relayout();
        }
    }

    /// A task or the renderer setup can progress.
    fn woken(&mut self) {
        if let Some(w) = &self.loop_waker {
            w.clear();
        }
        self.poll_renderer();
        if self.drive() {
            self.redraw();
        }
    }

    fn poll_renderer(&mut self) {
        let Some(f) = &mut self.pending_renderer else {
            return;
        };
        if let Poll::Ready(r) = f.as_mut().poll(&mut Context::from_waker(&self.waker)) {
            self.pending_renderer = None;
            let r = match r {
                Ok(r) => r,
                Err(e) => startup_failed(&e),
            };
            // Resizes during setup were scaled without the window's factor.
            let ((w, h), s) = (r.window().size(), r.window().scale() * self.zoom);
            self.viewport = (w as f32 / s, h as f32 / s);
            self.renderer = Some(r);
            self.update_insets();
            self.update_fullscreen();
            self.redraw();
        }
    }

    /// Polls tasks and rebuilds if they changed state, then does the same for
    /// tasks those rebuilds started. Running tasks wait for their next wake,
    /// so a source faster than a rebuild can't hold off painting. Returns
    /// whether anything changed.
    fn drive(&mut self) -> bool {
        let (mut changed, mut only_new) = (false, false);
        while task::poll(
            &mut self.tasks,
            &mut self.states,
            &self.waker,
            only_new,
            &mut self.dirty,
        ) {
            self.rebuild_dirty();
            (changed, only_new) = (true, true);
        }
        changed
    }

    fn relayout(&mut self) {
        crate::anim::set_motion(self.app.theme().motion);
        if WINDOW.replace(self.viewport) != self.viewport && WINDOW_READ.replace(false) {
            self.rebuild();
        }
        let stale = self.stale.replace(Vec::new()).map(|roots| {
            let at = |id| self.ids.iter().position(|n| *n == id);
            // A root missing now was inside a subtree rebuilt after it.
            let ranges = roots.into_iter().filter_map(at);
            ranges.map(|i| i..self.ends[i]).collect::<Vec<_>>()
        });
        let (root, ends, links) = (&self.root, &self.ends, &self.links);
        let theme = self.app.theme();
        // New app fonts or text sizes reach every node, not only the rebuilt ones.
        let stale = stale.filter(|_| (theme.fonts, theme.text, false) == self.types.base());
        self.types = TypeMap::new(&theme, ends, &self.kinds, |at| walk_to(root, links, at));
        self.measured = self.layout.measure(
            &self.ids,
            ends,
            &self.kinds,
            &mut |at| walk_to(root, links, at),
            &self.text,
            &self.types,
            self.viewport,
            self.insets,
            stale.as_deref(),
        );
        self.place();
    }

    /// Places every node from `measured`, running `scroll` only on the
    /// widgets that scroll. Focus leaves a node that turned inert (hidden).
    fn place(&mut self) {
        let now = self.now();
        let at: Vec<usize> = (0..self.kinds.len())
            .filter(|&i| self.kinds[i].scrolls)
            .collect();
        let scrollers = walk_to(&self.root, &self.links, &at);
        self.placed = place(
            &self.ids,
            &self.ends,
            &self.kinds,
            &scrollers,
            &self.measured,
            &mut self.states,
            now,
        );
        let placed = &self.placed;
        let inert = |id| {
            let i = self.ids.iter().position(|&n| n == id);
            i.is_some_and(|i| placed[i].inert)
        };
        if self.focused.is_some_and(inert) {
            self.set_focus(None);
        }
    }

    /// System bars cover part of an edge-to-edge window; the content rect is what's left.
    fn update_insets(&mut self) {
        let Some(r) = &self.renderer else {
            return;
        };
        let s = r.window().scale() * self.zoom;
        let insets = r.window().insets().map(|v| v as f32 / s);
        if insets != self.insets {
            self.insets = insets;
            INSETS.set(insets);
            // Views may pad by them.
            self.rebuild_due = true;
            log::info!("insets {:?}", self.insets);
        }
    }

    fn update_fullscreen(&mut self) {
        let Some(r) = &self.renderer else {
            return;
        };
        let on = r.window().fullscreen();
        self.fullscreen_is(on);
    }

    fn fullscreen_is(&mut self, on: bool) {
        if on != FULLSCREEN.replace(on) {
            self.app.fullscreen_changed(on);
            // Views may show or hide a fullscreen toggle.
            self.rebuild_due = true;
        }
    }

    /// The window's new size, physical px; laid out at the next
    /// [`flush_input`](Self::flush_input), as a drag sends several a frame.
    fn resized(&mut self, w: u32, h: u32) {
        self.resize = Some((w, h));
        self.request_redraw();
    }

    fn apply_resize(&mut self) {
        let Some((w, h)) = self.resize.take() else {
            return;
        };
        let scale = self.scale();
        if let Some(r) = &mut self.renderer {
            r.resize(w, h);
        }
        self.viewport = (w as f32 / scale, h as f32 / scale);
        self.update_insets();
        self.update_fullscreen();
        self.redraw();
    }

    fn redraw(&mut self) {
        self.relayout();
        self.request_redraw();
    }

    /// Redraw for changes that keep every size (hover, press, scroll, caret):
    /// only placement reruns.
    fn reposition(&mut self) {
        if self.ids.len() != self.measured.len() {
            return self.redraw();
        }
        self.place();
        self.request_redraw();
    }

    fn request_redraw(&self) {
        if let Some(r) = &self.renderer {
            r.window().request_redraw();
        }
    }

    /// Whether a widget stopped the event.
    /// Sends `Event::Timer` to each node whose `wake_at` time has come.
    fn fire_timers(&mut self) {
        let now = self.now();
        while let Some(k) = self.timers.iter().position(|t| t.0 <= now) {
            let id = self.timers.swap_remove(k).1;
            self.send_to(id, Event::Timer);
        }
    }

    fn send_to(&mut self, id: u64, ev: Event) {
        self.sole = Some(id);
        self.dispatch(ev);
        self.sole = None;
    }

    fn dispatch(&mut self, ev: Event) -> bool {
        if self.ids.len() != self.placed.len() {
            return false;
        }
        if let Some(took) = self.menu_input(&ev) {
            return took;
        }
        let mut updates = Vec::new();
        let mut copied = None;
        let mut redraw = false;
        let mut wake = None;
        let mut timers = Vec::new();
        let now = self.now();
        let mut focus = None;
        let mut kept = false;
        let mut menu = None;
        let keyboard = matches!(
            ev,
            Event::Text(_) | Event::Compose(_) | Event::ComposeCaret(_) | Event::Key(_)
        );
        let captured = self.captured.filter(|_| !matches!(ev, Event::Back));
        let find = |id: u64| self.ids.iter().position(|&n| n == id);
        let targets: Vec<usize> = match (keyboard, captured) {
            _ if matches!(ev, Event::Timer | Event::Blur) => {
                self.sole.and_then(find).into_iter().collect()
            }
            // Keys go to the focused widget, then to everyone topmost first until one stops them.
            (true, _) if matches!(ev, Event::Key(_)) => {
                let focused = self.focused.and_then(find);
                let rest = self
                    .order
                    .iter()
                    .rev()
                    .copied()
                    .filter(|&i| Some(i) != focused);
                focused.into_iter().chain(rest).collect()
            }
            (true, _) => self.focused.and_then(find).into_iter().collect(),
            (false, Some(id)) => find(id).into_iter().collect(),
            (false, None) if matches!(ev, Event::Cancel | Event::Back) => {
                self.order.iter().rev().copied().collect()
            }
            // Pointer events go to the nodes under them, the tracked ones and
            // layers (overlays watch for taps anywhere); no other node acts
            // on a pointer that isn't over it.
            (false, None) => {
                let ids = &self.ids;
                // A rebuild can move a node; find it again by id.
                let at = |&(i, id): &(usize, u64)| match ids.get(i) == Some(&id) {
                    true => Some(i),
                    false => ids.iter().position(|&n| n == id),
                };
                let mut t: Vec<usize> = self
                    .hovered
                    .iter()
                    .chain(&self.pressed)
                    .filter_map(at)
                    .collect();
                if let Some((x, y)) = pointer_at(&ev) {
                    // ponytail: scans every placed box; a spatial index if this shows up again.
                    let hits: Vec<(usize, u64)> = (0..ids.len())
                        .filter(|&i| {
                            let p = &self.placed[i];
                            p.rect.contains(x, y) && p.clip.contains(x, y)
                        })
                        .map(|i| (i, ids[i]))
                        .collect();
                    t.extend(hits.iter().map(|h| h.0));
                    if let Event::PointerDown { .. } = ev {
                        self.pressed = hits.clone();
                    }
                    self.hovered = hits;
                }
                t.extend(&self.layers);
                // Topmost first: layers, then descendants and later siblings.
                t.sort_unstable_by_key(|&i| std::cmp::Reverse(self.rank[i]));
                t.dedup();
                t
            }
        };
        // Hidden or sliding-out subtrees get no input, keys and Back included;
        // a capture that is already running keeps its events.
        let mut targets = targets;
        if keyboard || captured.is_none() {
            targets.retain(|&i| !self.placed[i].inert);
        }
        let mut sorted = targets.clone();
        sorted.sort_unstable();
        let widgets = walk_to(&self.root, &self.links, &sorted);
        let widget = |i: usize| widgets[sorted.binary_search(&i).unwrap()];
        let mut send = |i: usize, ev: &Event, states: &mut IdMap<State>| {
            let (id, p) = (self.ids[i], self.placed[i]);
            self.text.use_type(self.types.get(i));
            let mut cx = EventCx {
                now,
                rect: p.rect,
                clip: p.clip,
                content: p.content,
                focused: self.focused == Some(id),
                shift: self.mods.shift_key(),
                mouse: self.mouse,
                state: states.entry(id).or_default(),
                text: &self.text,
                updates: &mut updates,
                copied: &mut copied,
                capture: false,
                keep_focus: false,
                focus: None,
                stop: false,
                claim: false,
                redraw: false,
                wake: None,
                timer: None,
                menu: None,
            };
            widget(i).event(ev, &mut cx);
            if let Some((at, edits)) = cx.menu {
                menu =
                    edit_menu::Menu::new(id, p.rect, at, edits, self.app.edit_menu(), &self.text);
            }
            redraw |= cx.redraw;
            kept |= cx.keep_focus;
            if let Some(t) = cx.timer {
                timers.push((t, id));
            }
            if let Some(t) = cx.wake {
                wake = Some(wake.map_or(t, |w: Instant| w.min(t)));
            }
            if let Some(k) = cx.focus {
                focus = Some((id, k));
            }
            // A press taken by a capture never reached what it would have focused.
            if cx.capture {
                focus = None;
            }
            (cx.capture, cx.stop, cx.claim)
        };
        let mut stopped = false;
        let mut claimed: Option<usize> = None;
        let ends = &self.ends;
        for &i in &targets {
            // After a claim only the claimer's ancestors still get the event.
            if claimed.is_some_and(|c| !(i < c && c < ends[i])) {
                continue;
            }
            let (capture, stop, claim) = send(i, &ev, &mut self.states);
            if claim && claimed.is_none() {
                claimed = Some(i);
            }
            stopped = stop;
            if capture && self.captured.is_none() {
                self.captured = Some(self.ids[i]);
                // Only nodes that got pointer events can have a gesture to drop.
                for &j in targets.iter().filter(|&&j| j != i) {
                    send(j, &Event::Cancel, &mut self.states);
                }
                break;
            }
            if stop {
                break;
            }
        }
        if matches!(ev, Event::PointerUp { .. }) {
            self.captured = None;
            self.pressed.clear();
        }
        if matches!(ev, Event::Leave | Event::Cancel) {
            self.hovered.clear();
            self.pressed.clear();
        }
        if let Some(t) = wake {
            let soonest = |o: Option<Instant>| Some(o.map_or(t, |w| w.min(t)));
            self.event_wake = soonest(self.event_wake);
            self.next_frame = soonest(self.next_frame);
        }
        if let Some(t) = copied {
            match self.renderer.as_ref().map(|r| r.window()) {
                Some(w) if w.has_clipboard() => w.set_clipboard(&t),
                _ => self.clipboard.set(t),
            }
        }
        self.timers.extend(timers);
        // A tap that no widget claims for focus blurs the focused one.
        let mut blurred = None;
        // Nor does one the focused widget itself took, e.g. to stop its fling.
        kept |= self.captured.is_some() && self.captured == self.focused;
        if matches!(ev, Event::PointerDown { .. }) && !kept {
            self.focus_visible = false;
            blurred = self.focused;
            redraw |= self.set_focus(focus.map(|(id, k)| (id, Some(k))));
        } else if let (
            Event::ContextMenu { .. } | Event::PointerUp { .. } | Event::Timer,
            Some((id, k)),
        ) = (&ev, focus)
        {
            redraw |= self.set_focus(Some((id, Some(k))));
        }
        if let Some(m) = &mut menu {
            m.can_paste = self.can_paste();
            self.menu = menu;
            redraw = true;
        }

        let rebuild = !updates.is_empty();
        if rebuild {
            for (id, f) in updates {
                f(self.states.entry(id).or_default());
                self.dirty.push(id);
            }
            self.rebuild_dirty();
            self.drive();
        }
        if rebuild {
            self.redraw();
        } else if redraw {
            self.reposition();
        }
        if let Some(id) = blurred.filter(|&id| self.focused != Some(id)) {
            self.send_to(id, Event::Blur);
        }
        stopped
    }

    fn key_pressed(&mut self, key: &WKey, text: Option<&str>) {
        let command = if cfg!(target_os = "macos") {
            self.mods.super_key()
        } else {
            self.mods.control_key()
        };
        let shortcut =
            |k: &str| command && matches!(key, WKey::Character(c) if c.eq_ignore_ascii_case(k));
        if let WKey::Named(NamedKey::Tab) = key {
            return self.tab(!self.mods.shift_key());
        }
        let k = match key {
            WKey::Named(NamedKey::Backspace) => Some(Key::Backspace),
            WKey::Named(NamedKey::Delete) => Some(Key::Delete),
            WKey::Named(NamedKey::ArrowLeft) => Some(Key::Left),
            WKey::Named(NamedKey::ArrowRight) => Some(Key::Right),
            WKey::Named(NamedKey::ArrowUp) => Some(Key::Up),
            WKey::Named(NamedKey::ArrowDown) => Some(Key::Down),
            WKey::Named(NamedKey::Enter) => Some(Key::Enter),
            WKey::Named(NamedKey::PageUp) => Some(Key::PageUp),
            WKey::Named(NamedKey::PageDown) => Some(Key::PageDown),
            WKey::Named(NamedKey::Home) => Some(Key::Home),
            WKey::Named(NamedKey::End) => Some(Key::End),
            WKey::Named(NamedKey::Escape) => {
                self.dispatch(Event::Back);
                return;
            }
            _ if shortcut("a") => Some(Key::SelectAll),
            _ if shortcut("c") => Some(Key::Copy),
            _ if shortcut("x") => Some(Key::Cut),
            _ => None,
        };
        let char_key = || {
            let mut cs = text?.chars();
            cs.next()
                .filter(|c| !c.is_control() && cs.next().is_none() && !self.typing)
        };
        if let Some(k) = k {
            self.dispatch(Event::Key(k));
        } else if shortcut("v") && self.focused.is_some() {
            // Pasting is typing the clipboard's text.
            if let Some(t) = self.pasted()
                && !t.is_empty()
            {
                self.dispatch(Event::Text(t));
            }
        } else if let (true, WKey::Character(c)) = (command && !self.mods.alt_key(), key)
            && let Some(c) = c.chars().next()
        {
            let c = match self.mods.shift_key() {
                true => c.to_ascii_uppercase(),
                false => c.to_ascii_lowercase(),
            };
            self.dispatch(Event::Key(Key::Command(c)));
        // After the commands: winit's text for Ctrl+Z is a plain "z".
        } else if let Some(c) = char_key() {
            self.dispatch(Event::Key(Key::Char(c)));
        } else if !(self.mods.control_key() && !self.mods.alt_key() || self.mods.super_key())
            && let Some(t) = text
        {
            let t = printable(t);
            if !t.is_empty() {
                self.dispatch(Event::Text(t));
            }
        }
    }

    /// Input while the edit menu is open: what it takes, `Some(taken)`, or
    /// `None` to go on as usual, after closing it if the event does.
    fn menu_input(&mut self, ev: &Event) -> Option<bool> {
        let window = self.window_rect();
        let m = self.menu.as_mut()?;
        match *ev {
            Event::PointerDown { x, y } => match m.hit(window, x, y) {
                Some(i) => {
                    m.pressed = m.enabled(i).then_some(i);
                    self.request_redraw();
                    Some(true)
                }
                None => {
                    self.close_menu();
                    None
                }
            },
            Event::PointerMove { x, y } => {
                let at = m.hit(window, x, y).filter(|&i| m.enabled(i));
                let held = m.pressed.map(|_| true);
                if at != m.hovered {
                    m.hovered = at;
                    self.request_redraw();
                }
                held
            }
            Event::PointerUp { x, y } => {
                let i = m.pressed.take()?;
                if m.hit(window, x, y) == Some(i) {
                    let (edit, id, at) = (m.item(i), m.id, m.at);
                    self.close_menu();
                    self.edit(edit, id, at);
                } else {
                    self.request_redraw();
                }
                Some(true)
            }
            Event::Back => {
                self.close_menu();
                Some(true)
            }
            Event::Leave | Event::Cancel => {
                (m.hovered, m.pressed) = (None, None);
                self.request_redraw();
                None
            }
            Event::Text(_)
            | Event::Compose(_)
            | Event::ComposeCaret(_)
            | Event::Key(_)
            | Event::Wheel { .. }
            | Event::Pinch { .. }
            | Event::ContextMenu { .. } => {
                self.close_menu();
                None
            }
            _ => None,
        }
    }

    /// The window inside the system bars, logical px.
    fn window_rect(&self) -> Rect {
        let ([t, r, b, l], (w, h)) = (self.insets, self.viewport);
        Rect::new(l, t, w - l - r, h - t - b)
    }

    fn close_menu(&mut self) {
        self.menu = None;
        self.request_redraw();
    }

    /// Does what the edit menu's item says to the field `id`, which has focus.
    fn edit(&mut self, e: edit_menu::Edit, id: u64, (x, y): (f32, f32)) {
        use edit_menu::Edit;
        match e {
            Edit::Cut => _ = self.dispatch(Event::Key(Key::Cut)),
            Edit::Copy => _ = self.dispatch(Event::Key(Key::Copy)),
            Edit::Paste => {
                if let Some(t) = self.pasted().filter(|t| !t.is_empty()) {
                    self.dispatch(Event::Text(t));
                }
            }
            // With everything selected the menu comes back offering cut and copy.
            Edit::SelectAll => {
                self.dispatch(Event::Key(Key::SelectAll));
                self.send_to(id, Event::ContextMenu { x, y });
            }
        }
    }

    /// The clipboard's text as it would be typed, from the window's system
    /// clipboard if it has one.
    fn pasted(&mut self) -> Option<String> {
        let t = match self.renderer.as_ref().map(|r| r.window()) {
            Some(w) if w.has_clipboard() => w.get_clipboard(),
            _ => self.clipboard.get(),
        };
        let lines = |t: &str| {
            let t = t.replace("\r\n", "\n");
            t.chars()
                .filter(|&c| c == '\n' || !c.is_control())
                .collect()
        };
        t.map(|t| match self.multiline {
            true => lines(&t),
            false => printable(&t),
        })
    }

    fn can_paste(&mut self) -> bool {
        match self.renderer.as_ref().map(|r| r.window()) {
            Some(w) if w.has_clipboard() => w.has_clipboard_text(),
            _ => self.clipboard.get().is_some_and(|t| !t.is_empty()),
        }
    }

    /// Moves keyboard focus to the next (or previous) visible focusable widget, in tree order.
    // ponytail: every visible widget, also under an open dialog; trap focus in the top layer if that matters.
    fn tab(&mut self, forward: bool) {
        if self.ids.len() != self.placed.len() {
            return;
        }
        let nodes = walk(&self.root, &self.ids);
        let stops: Vec<(u64, Option<Keyboard>)> = nodes
            .iter()
            .zip(&self.placed)
            .filter_map(|(n, p)| {
                let f = n.w.focus()?;
                let seen = p.rect.intersect(&p.clip);
                (seen.w > 0.0 && seen.h > 0.0).then_some((n.id, f.keyboard))
            })
            .collect();
        let n = stops.len();
        if n == 0 {
            return;
        }
        let at = self
            .focused
            .and_then(|id| stops.iter().position(|s| s.0 == id));
        let next = match (at, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        self.focus_visible = true;
        let left = self.focused.filter(|&id| id != stops[next].0);
        self.set_focus(Some(stops[next]));
        self.reposition();
        if let Some(id) = left {
            self.send_to(id, Event::Blur);
        }
    }

    /// A finger's touch, logical px. Two fingers move one pointer with their
    /// midpoint and send [`Event::Pinch`]; a third is ignored.
    fn touch(&mut self, id: u64, phase: TouchPhase, x: f32, y: f32) {
        let i = self.fingers.iter().position(|f| f.0 == id);
        if phase != TouchPhase::Moved {
            self.flush_input();
        }
        match (phase, i) {
            (TouchPhase::Started, None) if self.fingers.is_empty() => {
                self.fingers.push((id, (x, y)));
                self.finger_shift = (0.0, 0.0);
                self.two_fingers = false;
                self.mouse = false;
                self.dispatch(Event::PointerDown { x, y });
            }
            (TouchPhase::Started, None) if self.fingers.len() == 1 => {
                let p = self.finger_pointer();
                self.fingers.push((id, (x, y)));
                self.keep_pointer(p);
                self.two_fingers = true;
            }
            (TouchPhase::Moved, Some(i)) => {
                if self.touch_moved.is_none() {
                    self.touch_moved = Some(self.spread());
                }
                self.fingers[i].1 = (x, y);
            }
            (TouchPhase::Ended, Some(i)) if self.fingers.len() == 2 => {
                let p = self.finger_pointer();
                self.fingers.remove(i);
                self.keep_pointer(p);
            }
            (TouchPhase::Ended, Some(_)) => {
                let (x, y) = self.finger_pointer();
                self.fingers.clear();
                // Two fingers aren't a tap: unless a widget captured the
                // gesture (a pinch, a drag), it ends without a release.
                match self.two_fingers && self.captured.is_none() {
                    true => self.dispatch(Event::Cancel),
                    false => self.dispatch(Event::PointerUp { x, y }),
                };
                self.dispatch(Event::Leave);
            }
            (TouchPhase::Cancelled, Some(_)) => {
                self.fingers.clear();
                self.captured = None;
                self.dispatch(Event::Cancel);
                self.dispatch(Event::Leave);
            }
            _ => {}
        }
    }

    fn midpoint(&self) -> (f32, f32) {
        let n = self.fingers.len().max(1) as f32;
        let (x, y) = self
            .fingers
            .iter()
            .fold((0.0, 0.0), |a, f| (a.0 + f.1.0, a.1 + f.1.1));
        (x / n, y / n)
    }

    fn finger_pointer(&self) -> (f32, f32) {
        let (x, y) = self.midpoint();
        (x + self.finger_shift.0, y + self.finger_shift.1)
    }

    fn keep_pointer(&mut self, p: (f32, f32)) {
        let (x, y) = self.midpoint();
        self.finger_shift = (p.0 - x, p.1 - y);
    }

    /// Distance between two fingers down.
    fn spread(&self) -> Option<f32> {
        let [(_, a), (_, b)] = self.fingers[..] else {
            return None;
        };
        Some((a.0 - b.0).hypot(a.1 - b.1))
    }

    /// Returns whether focus changed.
    fn set_focus(&mut self, to: Option<(u64, Option<Keyboard>)>) -> bool {
        let id = to.map(|(id, _)| id);
        let keyboard = to.and_then(|(_, k)| k);
        let changed = self.focused != id;
        if changed {
            self.menu = None;
        }
        self.focused = id;
        self.typing = keyboard.is_some();
        self.multiline = keyboard == Some(Keyboard::Multiline);
        // Tapping the focused input again brings back a keyboard the user dismissed.
        if changed || id.is_some() {
            #[cfg(test)]
            self.ime_requests.push(keyboard);
            if let Some(r) = &self.renderer {
                r.window().set_ime(keyboard);
            }
        }
        changed
    }

    fn paint(&mut self) {
        if let Some(r) = &mut self.renderer {
            r.set_hdr(self.app.hdr());
        }
        let zoom = self.app.zoom();
        if zoom != self.zoom
            && let Some(r) = &mut self.renderer
        {
            self.zoom = zoom;
            r.set_zoom(zoom);
            let (w, h) = r.window().size();
            self.resized(w, h);
        }
        self.apply_resize();
        self.fire_timers();
        let start = Instant::now();
        let mut frame = false;
        let (scene, spans) = self.scene(&mut frame);
        self.rebuild_if_due();
        // Empty when nothing changed: the retained frame is reused as is.
        let damage = self
            .prev
            .as_ref()
            .map(|(ps, pn)| damage(ps, pn, &scene, &spans).unwrap_or_default());
        self.next_frame = None;
        if let Some(r) = &mut self.renderer {
            match r.render(&scene, &mut self.text, damage) {
                // Canvas untouched: keep diffing against what it actually holds.
                Outcome::Failed => return,
                Outcome::Idle if frame && !self.occluded => {
                    // Monitors with an unknown rate report 0.
                    let mhz = r.window().refresh_mhz().filter(|&m| m > 0);
                    let interval = Duration::from_secs_f64(1000.0 / mhz.unwrap_or(60_000) as f64);
                    self.next_frame = Some(Instant::now() + interval);
                }
                Outcome::Idle => {}
                Outcome::Presented(waited) => {
                    self.stats.frame(
                        start.elapsed().saturating_sub(waited),
                        r.gpu_ms(),
                        scene.len(),
                    );
                    if frame {
                        r.window().request_redraw();
                    }
                }
            }
        }
        if !frame
            && !self.occluded
            && let Some(t) = self.wake
        {
            self.next_frame = Some(t);
        }
        if self.ime_area != self.ime_shown
            && let Some((r, a)) = self.renderer.as_ref().zip(self.ime_area)
        {
            r.window().set_ime_area(a);
            self.ime_shown = self.ime_area;
        }
        self.prev = Some((scene, spans));
    }

    fn scene(&mut self, frame: &mut bool) -> (Scene, Spans) {
        crate::anim::set_motion(self.app.theme().motion);
        let scale = self.scale();
        let now = self.now();
        if std::mem::take(&mut self.place) && self.ids.len() == self.measured.len() {
            self.place();
        }
        // Subtrees that can't show aren't walked or painted: rows scrolled far
        // away cost nothing. Layers escape their ancestors' clips, so a subtree
        // holding one is kept.
        let nodes = match self.placed.len() == self.ids.len() {
            true => {
                let bounds = subtree_bounds(&self.placed, &self.ends, &self.layers);
                let (placed, ends, layers) = (&self.placed, &self.ends, &self.layers);
                let holds_layer = |i: usize| {
                    let k = layers.partition_point(|&l| l <= i);
                    layers.get(k).is_some_and(|&l| l < ends[i])
                };
                walk_some(&self.root, &self.ids, ends, |i| {
                    culled(bounds[i], placed[i].clip) && !holds_layer(i)
                })
            }
            false => walk(&self.root, &self.ids).into_iter().map(Some).collect(),
        };
        // Painting resets the wake, so one an event asked for carries over until due.
        self.wake = self.event_wake.filter(|&t| t > now);
        self.event_wake = self.wake;
        let mut scene = Scene::default();
        // Partial redraws load the previous frame, so damage needs its own background.
        let (w, h) = self.viewport;
        let all = Rect::new(0.0, 0.0, w, h);
        scene.shape(
            all,
            0.0,
            self.app.background(),
            0.0,
            Color::TRANSPARENT,
            all,
        );
        self.text.begin_frame();
        let mut spans = Vec::with_capacity(nodes.len());
        let app_theme = self.app.theme();
        // The app's theme and each one made below it, and which a node uses.
        let mut sets = vec![app_theme];
        let mut themes: Vec<usize> = Vec::with_capacity(nodes.len());
        let mut alphas: Vec<f32> = Vec::with_capacity(nodes.len());
        let mut shadows: Vec<f32> = Vec::with_capacity(nodes.len());
        for n in &nodes {
            let Some(n) = n else {
                themes.push(0);
                alphas.push(1.0);
                shadows.push(1.0);
                continue;
            };
            let mut set = n.parent.map_or(0, |p| themes[p]);
            if let Some(t) = n.w.provide().and_then(|v| sets[set].with(v)) {
                set = sets.len();
                sets.push(t);
            }
            themes.push(set);
            let above = n.parent.map_or(1.0, |p| alphas[p]);
            let own = n.w.opacity(self.states.entry(n.id).or_default(), now);
            if own.is_some_and(|o| o.1) {
                *frame = true;
            }
            alphas.push(above * own.map_or(1.0, |o| o.0));
            let state = self.states.entry(n.id).or_default();
            let shade = n.w.shadow_opacity(state, now).unwrap_or(1.0);
            shadows.push(n.parent.map_or(1.0, |p| shadows[p]) * shade);
        }
        let placed = &self.placed;
        self.heroes
            .begin(nodes.iter().enumerate().filter_map(|(i, n)| {
                let (n, p) = (n.as_ref()?, placed.get(i)?);
                (!culled(p.rect, p.clip)).then_some(n.id)
            }));
        // Pictures in flight and what lies on them, drawn over the rest.
        let mut top = Scene::default();
        let mut ime = None;
        let mut top_spans: Spans = Vec::new();
        // Whether each node lies on one in flight, and its opacity there.
        let mut over: Vec<(bool, f32)> = vec![(false, 1.0); nodes.len()];
        for &i in &self.order {
            let (Some(n), p) = (&nodes[i], &self.placed[i]) else {
                continue;
            };
            let (in_top, lying) = n.parent.map_or((false, 1.0), |p| over[p]);
            over[i] = (in_top, lying);
            let start = scene.len();
            let top_start = top.len();
            if culled(p.rect, p.clip) {
                spans.push((n.id, start..start));
                continue;
            }
            #[cfg(debug_assertions)]
            if !self.kinds[i].scrolls
                && self.unscrolled.1.is_none()
                && self.unscrolled.0.insert(n.id)
            {
                let at = crate::widget::Placement {
                    clip: p.clip,
                    rest: p.rect,
                    anchor: p.rect,
                    content: p.content,
                };
                if n.w.scroll(&mut State::default(), at, now).is_some() {
                    self.unscrolled.1 = Some(n.id);
                    eprintln!(
                        "dfui: a widget at {:?} returns an offset from scroll() but not true from \
                         scrolls(), so its scroll() never runs",
                        p.rect
                    );
                }
            }
            let mut rebuild = false;
            self.text.use_type(self.types.get(i));
            let (own, other) = match in_top {
                true => (&mut top, &mut scene),
                false => (&mut scene, &mut top),
            };
            let mut cx = PaintCx {
                now,
                rect: p.rect,
                clip: p.clip,
                focused: self.focused == Some(n.id),
                theme: &sets[themes[i]],
                state: self.states.entry(n.id).or_default(),
                scene: own,
                text: &mut self.text,
                frame: &mut *frame,
                wake: &mut self.wake,
                place: &mut self.place,
                rebuild: &mut rebuild,
                scale,
                node: n.id,
                heroes: &mut self.heroes,
                top: other,
                in_top,
                window: all,
                mark: None,
                ime: None,
            };
            n.w.paint(&mut cx);
            let mark = cx.mark;
            if let Some(r) = cx.ime {
                ime = Some(Rect::new(
                    r.x * scale,
                    r.y * scale,
                    r.w * scale,
                    r.h * scale,
                ));
            }
            if rebuild {
                self.dirty.push(n.id);
            }
            // Up to its hero a widget fades with its ancestors, a picture in
            // flight not at all, and what comes after it also as it lands.
            for (s, is_top, from) in [(&mut scene, false, start), (&mut top, true, top_start)] {
                let end = s.len();
                let mark = mark.filter(|m| m.top == is_top);
                let a = alphas[i] * lying;
                if a < 1.0 {
                    s.fade(from..mark.map_or(end, |m| m.start), a);
                }
                if let Some(m) = mark {
                    s.fade(m.end..end, a * m.over);
                }
                if shadows[i] < 1.0 {
                    s.fade_shadows(from..end, shadows[i]);
                }
            }
            if let Some(m) = mark {
                over[i] = (m.top, lying * m.over);
            }
            spans.push((n.id, start..scene.len()));
            if top.len() > top_start {
                top_spans.push((!n.id, top_start..top.len()));
            }
        }
        self.heroes.end();
        let base = scene.len();
        scene.append(top);
        spans.extend((top_spans.into_iter()).map(|(id, r)| (id, base + r.start..base + r.end)));
        let to = self.focused.filter(|_| self.focus_visible).and_then(|id| {
            let i = self.ids.iter().position(|&n| n == id)?;
            let f = nodes[i].as_ref()?.w.focus()?;
            let (p, theme) = (&self.placed[i], &sets[themes[i]]);
            Some((
                focus::Outline {
                    rect: p.rect,
                    radius: theme.round(f.radius),
                },
                p.clip,
                theme.accent,
            ))
        });
        let start = scene.len();
        let (outline, clip) = (to.map(|t| t.0), to.map_or(all, |t| t.1));
        // The accent of the theme the focused widget is drawn in.
        let accent = to.map_or(app_theme.accent, |t| t.2);
        *frame |= self
            .ring
            .paint(self.focused, outline, accent, clip, now, &mut scene);
        // Its own id, so damage covers where the ring was and where it is.
        spans.push((u64::MAX, start..scene.len()));
        self.ime_area = ime;
        let start = scene.len();
        let window = self.window_rect();
        let field = (self.menu.as_ref()).and_then(|m| self.ids.iter().position(|&n| n == m.id));
        match (&self.menu, field) {
            (Some(m), Some(i)) => m.paint(&mut scene, &mut self.text, &sets[themes[i]], window),
            // Its field is gone.
            (Some(_), None) => self.menu = None,
            _ => {}
        }
        spans.push((u64::MAX - 1, start..scene.len()));
        self.text.end_frame();
        (scene, spans)
    }
}

/// How far past its box a widget may draw, e.g. a shadow's blur and offset.
const OVERDRAW: f32 = 48.0;

/// Whether nothing `rect` paints can show through `clip`, so its paint is skipped.
// ponytail: fixed overdraw margin; a per-widget paint bound if something draws farther out.
fn culled(rect: Rect, clip: Rect) -> bool {
    let m = OVERDRAW;
    let grown = Rect::new(rect.x - m, rect.y - m, rect.w + 2.0 * m, rect.h + 2.0 * m);
    let v = grown.intersect(&clip);
    v.w <= 0.0 || v.h <= 0.0
}

pub(crate) fn pointer_at(ev: &Event) -> Option<(f32, f32)> {
    match *ev {
        Event::PointerDown { x, y }
        | Event::PointerMove { x, y }
        | Event::PointerUp { x, y }
        | Event::ContextMenu { x, y }
        | Event::Wheel { x, y, .. }
        | Event::Pinch { x, y, .. } => Some((x, y)),
        _ => None,
    }
}

fn printable(t: &str) -> String {
    t.chars().filter(|c| !c.is_control()).collect()
}

struct Flat {
    ids: Vec<u64>,
    order: Vec<usize>,
    ends: Vec<usize>,
    /// Parent and place among its children of each node, for `walk_to`.
    links: Vec<(u32, u32)>,
    rank: Vec<usize>,
    layers: Vec<usize>,
    kinds: Vec<Kind>,
}

fn flat_ids(root: &Element, states: &mut IdMap<State>, tasks: &mut Tasks) -> Flat {
    flat(&flatten(root, states, tasks))
}

fn flat(nodes: &[Node<'_>]) -> Flat {
    let ends: Vec<usize> = nodes.iter().map(|n| n.end).collect();
    let layers = (0..nodes.len())
        .filter(|&i| nodes[i].w.layer().is_some())
        .collect();
    let kinds = nodes.iter().map(|n| Kind::of(n.w)).collect();
    flat_from(nodes.iter().map(|n| n.id).collect(), ends, layers, kinds)
}

fn flat_from(ids: Vec<u64>, ends: Vec<usize>, layers: Vec<usize>, kinds: Vec<Kind>) -> Flat {
    let order = order(&ends, &layers);
    let mut rank = vec![0; ids.len()];
    for (r, &i) in order.iter().enumerate() {
        rank[i] = r;
    }
    Flat {
        ids,
        links: links(&ends),
        ends,
        layers,
        rank,
        order,
        kinds,
    }
}
