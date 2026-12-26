//! Declarative UI framework that draws shapes, text and icons analytically in one wgpu shader.

// Proving wgpu's `Device` and `Queue` are `Sync` for `gpu()` recurses past the default.
#![recursion_limit = "256"]

pub mod anim;
mod caret;
mod hero;
pub mod icons;
mod idmap;
pub mod kinetic;
mod layout;
pub mod model;
mod outline;
pub mod path;
mod render;
mod runtime;
pub mod source;
mod text;
mod theme;
pub mod tokens;
mod widget;
pub mod widgets;

pub use anim::Animated;
pub use hero::Flight;
pub use path::{Path, Shape};
#[cfg(not(target_arch = "wasm32"))]
pub use render::gpu;
pub use render::{Bitmap, Color, Filter, Fit, Pixels, Placer, Radius, Rect, Shadow, hdr};
#[cfg(not(target_arch = "wasm32"))]
pub use runtime::Embedded;
#[cfg(not(target_arch = "wasm32"))]
pub use runtime::platform;
pub use runtime::task::{Notifier, Sleep, sleep};
pub use runtime::{Bench, EditItem, EditMenu, MenuLayout, fullscreen, insets, quit, window_size};
pub use source::{Cache, Latest, cached, polled};
#[cfg(not(target_arch = "wasm32"))]
pub use source::{Wanted, blocking};
pub use wgpu;
// Hook for the benches, outside the semver guarantee.
#[doc(hidden)]
pub use runtime::GpuBench;
/// Layout styles. Its version is part of dfui's: a taffy upgrade is a breaking change.
pub use taffy;
pub use taffy::Direction;
pub use text::{Font, Fonts, Text, TextLayout, TextLine, TextWord, Wrapped};
pub use theme::{
    Elevation, Ink, Radii, Role, Rounding, Shadows, TextSize, TextSizes, TextStyle, Theme,
};
pub use web_time::Instant;
pub use widget::{
    BuildCx, Element, Event, EventCx, Focus, Handle, Key, Keyboard, Layer, OnChange, OneOf2,
    OneOf3, OneOf4, PaintCx, Placement, Scope, State, Widget,
};
pub use widgets::Store;

// Compiles the README's examples as doc tests without publishing it as docs.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(doctest)]
#[doc = include_str!("../docs/icons.md")]
struct IconsDoctests;

/// Root of the UI. State lives in `stateful` widgets and in external sources
/// that builders read; `view` runs again whenever any of it changes.
pub trait App: 'static {
    /// Builds the whole UI. Runs on every rebuild, so keep it to building
    /// elements; parse assets and start work elsewhere.
    fn view(&self) -> Element;
    /// Colors for the whole app, read every frame.
    fn theme(&self) -> Theme {
        Theme::default()
    }
    /// The menu text fields open on a long press or a right click: a bar of
    /// icons by default. Read when one opens, so its labels follow the
    /// language.
    fn edit_menu(&self) -> EditMenu {
        EditMenu::default()
    }
    /// Window background, read every frame.
    fn background(&self) -> Color {
        self.theme().background
    }
    /// Desktop window title, read when the window opens.
    fn title(&self) -> String {
        "dfui".into()
    }
    /// The window's application id on Linux (Wayland app id, X11 class),
    /// read when the window opens. Desktops match it to the `.desktop` file
    /// of that name (or its `StartupWMClass`) for the dock icon and name.
    /// The executable's name by default.
    fn app_id(&self) -> String {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "dfui".into())
    }
    /// Inner size of the desktop window in logical px, read when it opens;
    /// `None` leaves it to the system.
    fn size(&self) -> Option<(f32, f32)> {
        None
    }
    /// Shows the desktop window borderless fullscreen. Follows this value as
    /// it changes, so a button only has to flip a flag in the app.
    fn fullscreen(&self) -> bool {
        false
    }
    /// The window is on screen again after being minimized, fully covered or
    /// in the background, e.g. to refresh old data. Not called when it first
    /// opens. Wake what shows the data with a [`Notifier`].
    /// Wayland and Windows desktops don't report a hidden window, so there it
    /// never runs.
    fn resumed(&self) {}
    /// The desktop window became fullscreen or left it, through
    /// [`fullscreen`](Self::fullscreen) or the window manager, e.g. to clear
    /// the flag `fullscreen` returns when the user left it another way.
    /// Views rebuild after it. Not called on the web and Android.
    fn fullscreen_changed(&self, _on: bool) {}
    /// Gives the desktop window a title bar and border, read when it opens;
    /// false for a kiosk or a window that draws its own.
    fn decorations(&self) -> bool {
        true
    }
    /// Multiplies the window's scale factor, so everything grows or shrinks,
    /// e.g. for a user's size setting. Read every frame.
    fn zoom(&self) -> f32 {
        1.0
    }
    /// Shows bitmaps' values above 1.0 (from [`Bitmap::from_texture`] with
    /// `Rgba16Float`) brighter than SDR white, on screens that take HDR10.
    /// [`hdr()`] tells whether that's on. Read every frame.
    fn hdr(&self) -> bool {
        false
    }
}

/// A function returning the view is an app with the default theme:
/// `dfui::run(view)`.
impl<F: Fn() -> Element + 'static> App for F {
    fn view(&self) -> Element {
        self()
    }
}

/// Opens a window showing `app` and runs until it's closed. On the web it
/// returns at once and the browser drives the app; on Android use
/// `dfui_android_glue::run`.
pub fn run<A: App>(app: A) {
    // Without it a panic in wasm only reports "unreachable executed".
    #[cfg(target_arch = "wasm32")]
    std::panic::set_hook(Box::new(|p| {
        web_sys::console::error_1(&p.to_string().into())
    }));
    let event_loop = winit::event_loop::EventLoop::new()
        .unwrap_or_else(|e| runtime::startup_failed(&format!("can't start the event loop: {e}")));
    runtime::Runtime::new(app).run(event_loop);
}
