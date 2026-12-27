use std::any::Any;
use std::borrow::Cow;
use std::marker::PhantomData;
use std::rc::Rc;
use web_time::Instant;

use taffy::{AvailableSpace, Size, Style};

use crate::hero::{Flight, Heroes, Mark};
use crate::path::{Path, Point, Quad, Shape};
use crate::render::{Bitmap, Color, Filter, Rect, Scene};
use crate::runtime::task::Task;
use crate::text::{Font, Text, TextLayout};
use crate::theme::{Elevation, Rounding, TextSize};

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    PointerDown {
        x: f32,
        y: f32,
    },
    PointerMove {
        x: f32,
        y: f32,
    },
    PointerUp {
        x: f32,
        y: f32,
    },
    /// Mouse wheel or touchpad, logical pixels: positive `dy` scrolls content
    /// up, positive `dx` scrolls it left. Shift turns a plain wheel sideways.
    Wheel {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
    },
    /// Two fingers spread (`scale` > 1) or closed by this factor since the
    /// last one, about their midpoint; ctrl+wheel or a touchpad pinch on desktop.
    Pinch {
        x: f32,
        y: f32,
        scale: f32,
    },
    /// A right click at (`x`, `y`), for a context menu: a text field opens
    /// its edit menu there. Sent to the nodes under it, like a press.
    ContextMenu {
        x: f32,
        y: f32,
    },
    /// Another widget captured the pointer; drop any in-progress gesture.
    Cancel,
    /// The pointer is gone: finger lifted or cursor left the window.
    Leave,
    /// Text typed while this widget has focus.
    Text(String),
    /// Text an input method is composing at the caret, e.g. a word in
    /// Japanese before it is chosen or an accent before its letter; it
    /// arrives as [`Event::Text`] once committed, and empty when it ends.
    Compose(String),
    /// Where the input method shows the caret in the text of the last
    /// [`Event::Compose`], if not at its end: bytes, more than none for the
    /// part it is working on, with the caret after it. `None` hides the caret.
    ComposeCaret(Option<std::ops::Range<usize>>),
    /// Key pressed while this widget has focus; with nothing focused, offered
    /// to every widget topmost first (see [`on_key`](crate::widgets::on_key)).
    Key(Key),
    /// Escape, or the Android back button: sent topmost first, so the
    /// uppermost overlay can dismiss itself and stop it.
    Back,
    /// A time this widget asked for with [`EventCx::wake_at`] has come; sent
    /// to that widget only, e.g. to fire a long press.
    Timer,
    /// Keyboard focus moved off this widget, by a tap elsewhere or Tab; sent
    /// to that widget only. One that is hidden or removed doesn't get it.
    Blur,
}

/// How a widget takes keyboard focus; see [`Widget::focus`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    /// Corners the focus ring follows; a large radius makes a pill.
    pub radius: Rounding,
    /// The soft keyboard to show while focused, for text fields.
    pub keyboard: Option<Keyboard>,
}

/// The soft keyboard a text field asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Keyboard {
    #[default]
    Text,
    Number,
    Email,
    /// A web address: `/`, `.` and `.com` within reach.
    Url,
    /// Keeps what's typed out of suggestions and the keyboard's learning.
    Password,
    /// Text whose Return key starts a new line.
    Multiline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Key {
    Backspace,
    Delete,
    /// Deletes whole graphemes covering this many UTF-16 units before the
    /// caret, the unit Android keyboards count in.
    DeleteBefore(usize),
    Left,
    Right,
    Home,
    End,
    SelectAll,
    Copy,
    Cut,
    Up,
    Down,
    /// Return, or the D-pad's centre on Android.
    Enter,
    /// Page Up, or a gamepad's left shoulder button or trigger on Android.
    PageUp,
    /// Page Down, or a gamepad's right shoulder button or trigger on Android.
    PageDown,
    /// A character key pressed while no text field is focused, e.g. a
    /// shortcut; a focused field gets it as [`Event::Text`] instead.
    Char(char),
    /// A character key pressed with Ctrl (Cmd on macOS), upper case with Shift too,
    /// e.g. `Command('z')` to undo; also while a text field is focused.
    /// Selecting all, copying, cutting and pasting into a field have keys of
    /// their own.
    Command(char),
}

/// A retained node description. `view` builds the tree and a state change
/// rebuilds its owner's subtree; framework-owned per-widget state survives
/// rebuilds, keyed by widget type and tree position or `key`.
pub struct Element {
    pub(crate) widget: Box<dyn Widget>,
    pub(crate) key: Option<u64>,
    /// Hash of the widget's type and the [`OneOf2`]-style arms around it, part
    /// of its node id: a different widget or arm at the same place is a new
    /// node, with fresh state and tasks.
    pub(crate) ty: u64,
    /// The widget's type name, for debug messages.
    #[cfg(debug_assertions)]
    pub(crate) name: &'static str,
}

impl Element {
    pub fn new<W: Widget + 'static>(w: W) -> Self {
        Element {
            widget: Box::new(w),
            key: None,
            ty: crate::idmap::hash(std::any::TypeId::of::<W>()),
            #[cfg(debug_assertions)]
            name: std::any::type_name::<W>(),
        }
    }

    /// Stable identity for state across rebuilds, e.g. items in a reorderable list.
    /// Rows of editable entries need an id kept with each entry, given when it's
    /// made, not its index: removing a row would hand its state to the next one.
    /// Keys of different types never match, so `Header` and `RowId(0)` can share
    /// a parent. Siblings of one widget type need distinct keys; a repeat gets
    /// its own state by its order among the repeats, and a warning in debug builds.
    pub fn key<K: std::hash::Hash + 'static>(mut self, key: K) -> Self {
        self.key = Some(crate::idmap::hash((std::any::TypeId::of::<K>(), key)));
        self
    }
}

/// Arms of a `match` that are different nodes even when they hold the same
/// widget type, so they don't share state, e.g. a `stateful` per screen.
pub enum OneOf2<A, B> {
    A(A),
    B(B),
}

/// [`OneOf2`] with three arms.
pub enum OneOf3<A, B, C> {
    A(A),
    B(B),
    C(C),
}

/// [`OneOf2`] with four arms.
pub enum OneOf4<A, B, C, D> {
    A(A),
    B(B),
    C(C),
    D(D),
}

macro_rules! one_of {
    ($name:ident, $($arm:ident $i:literal),+) => {
        impl<$($arm: Into<Element>),+> From<$name<$($arm),+>> for Element {
            fn from(o: $name<$($arm),+>) -> Self {
                let (mut e, arm): (Element, u8) = match o {
                    $($name::$arm(w) => (w.into(), $i)),+
                };
                e.ty = crate::idmap::hash((e.ty, arm));
                e
            }
        }
    };
}

one_of!(OneOf2, A 0, B 1);
one_of!(OneOf3, A 0, B 1, C 2);
one_of!(OneOf4, A 0, B 1, C 2, D 3);

/// Boxes [`Widget::scroll`] works from, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// What children are clipped to: the widget's box, or for a
    /// [`Layer::Parent`] widget the box its children rest in, moved to stay in
    /// the window.
    pub clip: Rect,
    /// Where a layer's children rest before scrolling; `clip` otherwise.
    pub rest: Rect,
    /// A layer's anchor: its parent's box, or the window; `clip` otherwise.
    pub anchor: Rect,
    /// Extent of the children, for a scroller's range.
    pub content: Size<f32>,
}

/// What a layer widget is laid out over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Its parent's box, e.g. a dropdown menu or tooltip.
    Parent,
    /// The window, inside the system bars, e.g. a dialog or drawer.
    Window,
    /// The whole screen, under the system bars too, e.g. a map behind
    /// translucent bars. Pad what must stay clear by [`crate::insets`].
    Screen,
}

/// Primitive building block. Composite widgets are plain functions returning
/// [`Element`]; implement this only for new layout/paint/input behavior.
pub trait Widget {
    fn style(&self) -> Style {
        Style::default()
    }

    fn children(&self) -> &[Element] {
        &[]
    }

    /// The same children as `children`, so a state change below rebuilds
    /// only the subtree that owns the state. Without it, a change below this
    /// widget rebuilds the whole tree.
    fn children_mut(&mut self) -> &mut [Element] {
        &mut []
    }

    /// Runs before `children` with this node's id, state slot and providers;
    /// lets a widget build its subtree from framework-owned state.
    fn expand(&self, _cx: &mut BuildCx) {}

    /// Drops what `expand` built, so the next `expand` builds it again from
    /// the state as it is now.
    fn unexpand(&mut self) {}

    /// Takes this subtree out of the layout flow: it covers [`Layer`]'s box,
    /// isn't clipped by ancestors, paints above and gets input before the
    /// rest of the tree.
    fn layer(&self) -> Option<Layer> {
        None
    }

    /// Whether this subtree is drawn but ignores the pointer.
    fn inert(&self) -> bool {
        false
    }

    /// Whether the nearest enclosing `scroll` should bring this widget into
    /// view; see [`revealed`](crate::widgets::revealed).
    #[doc(hidden)]
    fn reveals(&self) -> bool {
        false
    }

    /// Whether this child of a scroller stays over the scroller's own box,
    /// out of what scrolls, e.g. its scrollbar.
    #[doc(hidden)]
    fn pinned(&self) -> bool {
        false
    }

    /// Lets Tab move keyboard focus here. The focused widget gets keys first
    /// and handles Enter, Space or arrows when [`EventCx::focused`].
    fn focus(&self) -> Option<Focus> {
        None
    }

    /// Value made available to descendants through [`Scope::get`].
    fn provide(&self) -> Option<&dyn Any> {
        None
    }

    /// The opacity this widget applies to itself and its subtree at `now`,
    /// and whether it is still changing; see [`opacity`](crate::widgets::opacity).
    #[doc(hidden)]
    fn opacity(&self, _state: &mut State, _now: Instant) -> Option<(f32, bool)> {
        None
    }

    /// Like [`opacity`](Widget::opacity), applied to the subtree's shadows only.
    #[doc(hidden)]
    fn shadow_opacity(&self, _state: &mut State, _now: Instant) -> Option<f32> {
        None
    }

    /// Intrinsic size of a leaf (children-less) widget.
    fn measure(
        &self,
        _known: Size<Option<f32>>,
        _available: Size<AvailableSpace>,
        _text: &Text,
    ) -> Size<f32> {
        Size::ZERO
    }

    /// Hash of everything `measure` reads besides its arguments. Layout is
    /// kept across rebuilds and a leaf is only re-measured when this changes,
    /// so widgets whose size depends on their data must override it.
    fn measure_key(&self) -> u64 {
        0
    }

    /// Children are clipped to `at.clip` and shifted by the returned offset,
    /// as of frame time `now`. Runs only when [`scrolls`](Widget::scrolls)
    /// returns true; debug builds warn about one that returns an offset
    /// without it.
    fn scroll(&self, _state: &mut State, _at: Placement, _now: Instant) -> Option<(f32, f32)> {
        None
    }

    /// Whether [`scroll`](Widget::scroll) can move or hide the children;
    /// placement runs `scroll` only on widgets that say so.
    fn scrolls(&self) -> bool {
        false
    }

    /// Whether children moved by `scroll` are clipped to this widget's box.
    fn clips(&self) -> bool {
        true
    }

    fn paint(&self, _cx: &mut PaintCx) {}

    /// Pointer events reach a widget while the pointer is over it, once more
    /// when it leaves, and throughout a press that began on it; layers get
    /// them all.
    fn event(&self, _ev: &Event, _cx: &mut EventCx) {}
}

/// Framework-owned per-widget state slot.
#[derive(Default)]
pub struct State(Option<Box<dyn Any>>);

impl State {
    pub fn get<T: Default + 'static>(&mut self) -> &mut T {
        self.get_or_insert_with(T::default)
    }

    pub(crate) fn get_or_insert_with<T: 'static>(&mut self, init: impl FnOnce() -> T) -> &mut T {
        if !self.0.as_ref().is_some_and(|b| b.is::<T>()) {
            self.0 = Some(Box::new(init()));
        }
        self.0.as_mut().unwrap().downcast_mut().unwrap()
    }
}

/// Typed reference to a stateful widget's state, cheap to capture in handlers.
pub struct Handle<S> {
    pub(crate) id: u64,
    _s: PhantomData<fn() -> S>,
}

impl<S> Handle<S> {
    pub(crate) fn new(id: u64) -> Self {
        Handle {
            id,
            _s: PhantomData,
        }
    }
}

impl<S> Clone for Handle<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for Handle<S> {}

impl<S: 'static> Handle<S> {
    /// A handler that applies `f` to this state, e.g. `on_click(h.with(|ui| ui.n += 1))`.
    pub fn with(self, f: impl Fn(&mut S) + 'static) -> impl Fn(&mut EventCx) + Clone + 'static {
        let f = Rc::new(f);
        move |cx| {
            let f = f.clone();
            cx.update(self, move |ui| f(ui))
        }
    }

    /// A handler that writes a reported value into this state, e.g.
    /// `on_change(h.set(|ui, v| ui.query = v))`.
    pub fn set<V: 'static>(
        self,
        f: impl Fn(&mut S, V) + 'static,
    ) -> impl Fn(&mut EventCx, V) + Clone + 'static {
        let f = Rc::new(f);
        move |cx, v| {
            let f = f.clone();
            cx.update(self, move |ui| f(ui, v))
        }
    }
}

pub(crate) type Update = (u64, Box<dyn FnOnce(&mut State)>);

/// A handler for the value a widget reports (a toggle's state, a slider's
/// value, a picked index), as widgets with an `on_change` store it.
pub type OnChange<T> = Box<dyn Fn(&mut EventCx, T)>;

/// Values provided by ancestors (`provide`), innermost last.
#[derive(Clone, Copy)]
pub struct Scope<'a>(pub(crate) &'a [&'a dyn Any]);

impl<'a> Scope<'a> {
    /// The nearest ancestor-provided `T`.
    pub fn get<T: 'static>(&self) -> Option<&'a T> {
        self.0.iter().rev().find_map(|v| v.downcast_ref())
    }
}

pub struct BuildCx<'a> {
    pub id: u64,
    pub state: &'a mut State,
    pub scope: Scope<'a>,
    /// This node's task so far, for a builder to claim into `task`.
    pub(crate) offered: Option<Task>,
    /// This node's task after `expand`; a task not claimed is dropped.
    pub(crate) task: Option<Task>,
}

pub struct PaintCx<'a> {
    /// Frame time, shared by every widget painted this frame.
    pub now: Instant,
    pub rect: Rect,
    pub clip: Rect,
    pub focused: bool,
    pub theme: &'a crate::Theme,
    pub state: &'a mut State,
    pub(crate) scene: &'a mut Scene,
    pub(crate) text: &'a mut Text,
    pub(crate) frame: &'a mut bool,
    pub(crate) wake: &'a mut Option<Instant>,
    pub(crate) place: &'a mut bool,
    pub(crate) rebuild: &'a mut bool,
    pub(crate) scale: f32,
    pub(crate) node: u64,
    pub(crate) heroes: &'a mut Heroes,
    /// The scene drawn over everything, or the other one when `scene` is it.
    pub(crate) top: &'a mut Scene,
    pub(crate) in_top: bool,
    pub(crate) window: Rect,
    pub(crate) mark: Option<Mark>,
    /// The focused text field's caret, for the input method's candidates.
    pub(crate) ime: Option<Rect>,
}

impl PaintCx<'_> {
    /// `r`, placed in the widget as if it read left to right, where it goes.
    pub(crate) fn mirror(&self, r: Rect) -> Rect {
        self.text.mirror(self.rect, r)
    }

    /// The text engine this widget paints with, in its theme's fonts and
    /// sizes: layouts, [`ascent`](Text::ascent), and glyph outlines for text
    /// drawn as paths, without loading the fonts again.
    pub fn text_engine(&self) -> &Text {
        self.text
    }

    /// Which way the interface reads here: a widget that draws a left and a
    /// right side itself swaps them when it is right to left.
    pub fn direction(&self) -> taffy::Direction {
        self.text.direction()
    }

    /// Where the focused text field's caret is, so an input method's
    /// candidate window opens beside it.
    pub(crate) fn ime_area(&mut self, r: Rect) {
        if self.focused {
            self.ime = Some(r);
        }
    }

    /// `size` in logical px, in this widget's theme.
    pub fn px(&self, size: impl Into<TextSize>) -> f32 {
        self.theme.text.style(size.into()).size
    }

    /// Paints a picture several widgets share under `tag`, e.g. a thumbnail
    /// and the photo it opens: `f` draws it in [`Flight::rect`]. One widget
    /// shows it at a time, the last to appear; as it moves to another it
    /// flies there from where it was, over everything else. What this widget
    /// paints after it, and its children, count as lying on the picture:
    /// hidden while another widget shows it, faded in as it lands. Once per
    /// widget.
    pub fn hero(
        &mut self,
        tag: impl std::hash::Hash,
        rect: Rect,
        f: impl FnOnce(&mut Self, Flight),
    ) {
        let tag = crate::idmap::hash(tag);
        let Some(flight) = self.heroes.claim(tag, self.node, rect, self.now) else {
            let at = self.scene.len();
            self.mark = Some(Mark {
                top: self.in_top,
                start: at,
                end: at,
                over: 0.0,
            });
            return;
        };
        if flight.t >= 1.0 {
            f(self, flight);
            return;
        }
        *self.frame = true;
        if !self.in_top {
            std::mem::swap(&mut self.scene, &mut self.top);
            self.in_top = true;
        }
        let start = self.scene.len();
        let clip = std::mem::replace(&mut self.clip, self.window);
        f(self, flight);
        self.clip = clip;
        self.mark = Some(Mark {
            top: true,
            start,
            end: self.scene.len(),
            over: (2.0 * flight.t - 1.0).max(0.0),
        });
    }

    /// Physical pixels per logical px on the display painted to: the window's
    /// scale factor times [`App::zoom`](crate::App::zoom); 1 off screen. For
    /// widgets that render their own bitmaps at full resolution, e.g. a page
    /// of a PDF: a box `w` logical px wide needs `w * cx.scale()` pixels.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// `f` with this widget's state and the context together, which
    /// `cx.state.get()` can't give: its borrow blocks every `cx` method.
    /// `cx.state` reads as empty inside `f`.
    pub fn with_state<T: Default + 'static, R>(
        &mut self,
        f: impl FnOnce(&mut T, &mut Self) -> R,
    ) -> R {
        let mut taken = std::mem::take(&mut *self.state);
        let r = f(taken.get(), self);
        *self.state = taken;
        r
    }

    /// `ink` in this widget's theme.
    pub fn color(&self, ink: impl Into<crate::Ink>) -> Color {
        match ink.into() {
            crate::Ink::Fixed(c) => c,
            crate::Ink::Role(r) => self.theme.color(r),
            crate::Ink::Content => self.theme.ink,
        }
    }

    /// Rebuild this widget's subtree after this frame, for widgets that build
    /// their children from what is on screen (a virtualized list scrolled past
    /// the rows it built).
    pub fn request_rebuild(&mut self) {
        *self.frame = true;
        *self.rebuild = true;
    }

    /// Paint again next frame, for animations or live readouts.
    pub fn request_frame(&mut self) {
        *self.frame = true;
    }

    /// Re-run placement ([`Widget::scroll`]) and paint again next frame, for
    /// animated scroll offsets.
    pub fn request_placement(&mut self) {
        *self.frame = true;
        *self.place = true;
    }

    /// Paint again at `t`, for slow animations like a caret blink; the
    /// runtime sleeps until then instead of painting every frame.
    pub fn request_frame_at(&mut self, t: Instant) {
        *self.wake = Some(self.wake.map_or(t, |w| w.min(t)));
    }

    /// Fills `path` through the glyph renderer.
    pub fn path(&mut self, path: &Path, color: Color) {
        self.fill_path(path, None, color);
    }

    /// Fills `path` only where `mask` covers it: the edges stay `path`'s, and
    /// `mask` just decides how much shows, e.g. to reveal a shape progressively.
    pub fn path_masked(&mut self, path: &Path, mask: &Path, color: Color) {
        self.fill_path(path, Some(mask), color);
    }

    fn fill_path(&mut self, path: &Path, mask: Option<&Path>, color: Color) {
        let quads = || path.contours.iter().flatten();
        let mask_quads = || mask.into_iter().flat_map(|m| m.contours.iter().flatten());
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in quads().chain(mask_quads()).flatten() {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        if !span.is_finite() || span <= 0.0 || mask.is_some_and(|m| m.contours.is_empty()) {
            return;
        }
        // Stored like a glyph: y up, scaled to a unit box, which keeps the
        // shader's line test and precision where glyphs have them.
        let s = 1.0 / span;
        let unit = |q: &Quad| q.map(|[x, y]| [(x - lo[0]) * s, (hi[1] - y) * s]);
        // Out-and-back slivers at the corners give a path and its mask one
        // box, so the shader reads both with the same coordinates.
        let far = [(hi[0] - lo[0]) * s, (hi[1] - lo[1]) * s];
        let (p0, p1, p2, p3) = ([0.0; 2], [1e-4, 0.0], far, [far[0] - 1e-4, far[1]]);
        let rim = [[p0, p0, p1], [p1, p1, p0], [p2, p2, p3], [p3, p3, p2]];
        let corners = mask.map(|_| rim).into_iter().flatten();
        // 1px padding keeps the edge antialiasing.
        let body = quads().map(unit).chain(corners).collect();
        let Some(g) = self.text.outlines.transient(body, s) else {
            return;
        };
        let cover = mask.and_then(|_| {
            let edge = mask_quads().map(unit).chain(rim);
            self.text.outlines.transient(edge.collect(), s)
        });
        let [x0, y0, x1, y1] = g.bbox;
        let r = Rect::new(lo[0] + x0 / s, hi[1] - y1 / s, (x1 - x0) / s, (y1 - y0) / s);
        let bands = [g.header as f32, g.bands_h as f32, g.bands_v as f32];
        let cover = cover.map(|c| [c.header as f32, c.bands_h as f32, c.bands_v as f32]);
        self.scene
            .glyph(r, [x0, y1, x1, y0], color, self.clip, bands, cover);
    }

    /// `shape` with its view box mapped onto `r`; stored once, so drawing it
    /// at any size or every frame is cheap.
    pub fn shape(&mut self, shape: &Shape, r: Rect, color: Color) {
        self.text.draw_shape(shape, r, color, self.clip, self.scene);
    }

    /// Outline of `c` at `size` px, pen at the origin on the baseline.
    pub fn glyph_path(&self, font: Font, c: char, size: f32) -> Option<Path> {
        self.text.glyph_path(font, c, size)
    }

    pub fn fill(&mut self, r: Rect, radius: impl Into<Rounding>, color: Color) {
        let radius = self.theme.round(radius);
        self.scene
            .shape(r, radius, color, 0.0, Color::TRANSPARENT, self.clip);
    }

    pub fn fill_bordered(
        &mut self,
        r: Rect,
        radius: impl Into<Rounding>,
        color: Color,
        border: f32,
        border_color: Color,
    ) {
        let radius = self.theme.round(radius);
        self.scene
            .shape(r, radius, color, border, border_color, self.clip);
    }

    pub fn shadow(&mut self, r: Rect, radius: impl Into<Rounding>, s: impl Into<Elevation>) {
        let s = self.theme.elevate(s);
        if s.color.a <= 0.0 {
            return;
        }
        let radius = self.theme.round(radius);
        self.scene.shadow(r, radius, s, self.clip);
    }

    /// `bitmap` stretched over `r`, multiplied by `tint` ([`Color::WHITE`] keeps it as is).
    pub fn image(&mut self, r: Rect, bitmap: &Bitmap, radius: impl Into<Rounding>, tint: Color) {
        let whole = Rect::new(0.0, 0.0, bitmap.width() as f32, bitmap.height() as f32);
        self.image_region(r, bitmap, whole, radius, tint, Filter::Linear);
    }

    /// Like [`image`](Self::image), but only `src`, a part of `bitmap` in its
    /// pixels, sampled with `filter`. [`Fit::place`](crate::Fit::place) works out both boxes.
    pub fn image_region(
        &mut self,
        r: Rect,
        bitmap: &Bitmap,
        src: Rect,
        radius: impl Into<Rounding>,
        tint: Color,
        filter: Filter,
    ) {
        let radius = self.theme.round(radius);
        self.scene
            .image(r, bitmap, src, radius, tint, filter, self.clip);
    }

    /// Paints what `f` paints clipped to `r` as well.
    pub fn with_clip<R>(&mut self, r: Rect, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.clip;
        self.clip = saved.intersect(&r);
        let out = f(self);
        self.clip = saved;
        out
    }

    /// `s` cut to fit `max_lines` lines of `max_width`, ending in "…" when cut.
    pub fn truncate<'s>(
        &self,
        s: &'s str,
        font: Font,
        size: impl Into<TextSize>,
        max_width: f32,
        max_lines: usize,
    ) -> Cow<'s, str> {
        self.text.truncate(s, font, size, max_width, max_lines)
    }

    /// `s` laid out as `text` would draw it, for its `width` and `height`.
    pub fn measure(
        &self,
        s: &str,
        font: Font,
        size: impl Into<TextSize>,
        max_width: Option<f32>,
    ) -> Rc<TextLayout> {
        self.text.layout(s, font, size, max_width)
    }

    pub fn text(
        &mut self,
        s: &str,
        font: Font,
        size: impl Into<TextSize>,
        color: Color,
        max_width: Option<f32>,
        origin: (f32, f32),
    ) {
        self.text.draw(
            s, font, size, max_width, origin, color, self.clip, self.scene,
        );
    }

    /// `s` along the line through `points`, each letter turned to it: text
    /// on a curve, from [`path::flatten`](crate::path::flatten), or at an
    /// angle, on a straight line. The baseline starts at `origin`, which is
    /// px along the line and px to its right, so a negative one lifts text
    /// that reads left to right off the line. Letters past an end aren't
    /// drawn; on a line that ends where it starts they go around. To centre
    /// it, compare [`path::length`](crate::path::length) and
    /// [`measure`](Self::measure). Moving it costs no more than drawing it.
    pub fn text_along(
        &mut self,
        s: &str,
        font: Font,
        size: impl Into<TextSize>,
        color: Color,
        points: &[Point],
        origin: (f32, f32),
    ) {
        self.text.draw_along(
            s,
            font,
            size.into(),
            color,
            points,
            origin,
            self.clip,
            self.scene,
        );
    }
}

pub struct EventCx<'a> {
    /// When the event was dispatched.
    pub now: Instant,
    pub rect: Rect,
    pub clip: Rect,
    /// Extent of laid-out children, relative to this widget's origin.
    pub content: Size<f32>,
    pub focused: bool,
    /// Shift is held: arrows and clicks extend a selection.
    pub shift: bool,
    /// The press came from a mouse, which opens menus with a right click
    /// rather than a long press.
    pub(crate) mouse: bool,
    pub state: &'a mut State,
    pub(crate) text: &'a Text,
    pub(crate) updates: &'a mut Vec<Update>,
    pub(crate) copied: &'a mut Option<String>,
    pub(crate) capture: bool,
    /// A captured press that leaves the keyboard focus where it is.
    pub(crate) keep_focus: bool,
    pub(crate) focus: Option<Keyboard>,
    pub(crate) stop: bool,
    pub(crate) claim: bool,
    pub(crate) redraw: bool,
    pub(crate) wake: Option<Instant>,
    pub(crate) timer: Option<Instant>,
    pub(crate) menu: Option<((f32, f32), Edits)>,
}

/// What a text field's edit menu offers.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Edits {
    pub cut: bool,
    pub copy: bool,
    pub paste: bool,
    pub select_all: bool,
}

impl EventCx<'_> {
    /// Which way the interface reads here; see [`PaintCx::direction`].
    pub fn direction(&self) -> taffy::Direction {
        self.text.direction()
    }

    /// `x` in this widget as if it read left to right.
    pub(crate) fn mirror_x(&self, x: f32) -> f32 {
        self.text.mirror_x(self.rect, x)
    }

    /// Left and Right swapped where the interface reads right to left, for a
    /// widget whose values grow along it.
    pub(crate) fn mirror_key(&self, k: Key) -> Key {
        match k {
            Key::Left if self.direction().is_rtl() => Key::Right,
            Key::Right if self.direction().is_rtl() => Key::Left,
            k => k,
        }
    }

    /// `f` with this widget's state and the context together, e.g. to
    /// update a drag and `capture` the pointer; `cx.state.get()` can't, as
    /// its borrow blocks every `cx` method. `cx.state` reads as empty inside `f`.
    pub fn with_state<T: Default + 'static, R>(
        &mut self,
        f: impl FnOnce(&mut T, &mut Self) -> R,
    ) -> R {
        let mut taken = std::mem::take(&mut *self.state);
        let r = f(taken.get(), self);
        *self.state = taken;
        r
    }

    pub fn hit(&self, x: f32, y: f32) -> bool {
        self.rect.contains(x, y) && self.clip.contains(x, y)
    }

    /// Modify a stateful widget's state after this event; its subtree is rebuilt.
    pub fn update<S: 'static>(&mut self, h: Handle<S>, f: impl FnOnce(&mut S) + 'static) {
        let apply = move |st: &mut State| {
            if let Some(s) = st.0.as_mut().and_then(|b| b.downcast_mut()) {
                f(s);
            }
        };
        self.updates.push((h.id, Box::new(apply)));
    }

    /// Route all pointer events to this widget until pointer up; others get `Cancel`.
    pub fn capture(&mut self) {
        self.capture = true;
    }

    /// Put `text` on the clipboard after this event.
    pub fn copy(&mut self, text: impl Into<String>) {
        *self.copied = Some(text.into());
    }

    /// Take keyboard focus; on touch devices this shows the given soft keyboard.
    pub fn focus(&mut self, keyboard: Keyboard) {
        self.focus = Some(keyboard);
    }

    /// Opens the edit menu at (`x`, `y`) after this event, acting on the
    /// focused widget through [`Key::Cut`], [`Key::Copy`], [`Key::SelectAll`]
    /// and pasting as [`Event::Text`].
    pub(crate) fn edit_menu(&mut self, at: (f32, f32), edits: Edits) {
        self.menu = Some((at, edits));
    }

    /// Don't offer this event to ancestors.
    pub fn stop(&mut self) {
        self.stop = true;
    }

    /// Keep this pointer event from widgets under the pointer that aren't
    /// this one's ancestors: a tapped button over a tappable page takes the
    /// tap alone, while a `scroll` around it still sees the press.
    pub(crate) fn claim(&mut self) {
        self.claim = true;
    }

    pub fn request_redraw(&mut self) {
        self.redraw = true;
    }

    /// Paint again at `t`. As [`PaintCx::request_frame_at`], but from an
    /// event; to act at `t`, e.g. on a long press, use [`wake_at`](Self::wake_at).
    pub fn request_frame_at(&mut self, t: Instant) {
        self.wake = Some(self.wake.map_or(t, |w| w.min(t)));
    }

    /// Sends this widget [`Event::Timer`] at `t`, e.g. a long press's
    /// deadline set on pointer down. Ask again for each timer; the earliest
    /// of several asked in one event is kept.
    pub fn wake_at(&mut self, t: Instant) {
        self.timer = Some(self.timer.map_or(t, |w| w.min(t)));
        self.request_frame_at(t);
    }
}
