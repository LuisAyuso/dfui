//! Desktop and web: [`Runtime`] as a winit [`ApplicationHandler`].

use std::sync::Arc;

use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Fullscreen, Window, WindowId};

use super::Runtime;
use super::startup_failed;
use super::task::{self, LoopWaker};
use crate::App;
use crate::render::{Host, Rect, Renderer};
use crate::widget::{Event, Keyboard};

impl<A: App> Runtime<A> {
    pub fn run(mut self, event_loop: EventLoop<()>) {
        let proxy = std::sync::Mutex::new(event_loop.create_proxy());
        // Fails only once the loop has exited.
        let w = LoopWaker::new(move || {
            let _ = proxy.lock().unwrap().send_event(());
        });
        self.waker = w.clone().into();
        self.loop_waker = Some(w);
        self.drive();
        #[cfg(target_arch = "wasm32")]
        winit::platform::web::EventLoopExtWebSys::spawn_app(event_loop, self);
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(e) = event_loop.run_app(&mut self) {
            startup_failed(&format!("the event loop failed: {e}"));
        }
    }
}

impl Host for Arc<Window> {
    fn surface(
        &self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError> {
        instance.create_surface(self.clone())
    }
    fn size(&self) -> (u32, u32) {
        self.inner_size().into()
    }
    fn scale(&self) -> f32 {
        self.scale_factor() as f32
    }
    fn request_redraw(&self) {
        Window::request_redraw(self);
    }
    fn pre_present(&self) {
        self.pre_present_notify();
    }
    fn refresh_mhz(&self) -> Option<u32> {
        self.current_monitor()?.refresh_rate_millihertz()
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn fullscreen(&self) -> bool {
        Window::fullscreen(self).is_some()
    }
    fn set_fullscreen(&self, on: bool) {
        Window::set_fullscreen(self, on.then_some(Fullscreen::Borderless(None)));
    }
    fn set_ime(&self, keyboard: Option<Keyboard>) {
        // Not for passwords, which an input method shouldn't see or learn.
        self.set_ime_allowed(keyboard.is_some_and(|k| k != Keyboard::Password));
    }
    fn set_ime_area(&self, r: Rect) {
        use winit::dpi::{PhysicalPosition, PhysicalSize};
        self.set_ime_cursor_area(PhysicalPosition::new(r.x, r.y), PhysicalSize::new(r.w, r.h));
    }
}

impl<A: App> ApplicationHandler for Runtime<A> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.fullscreen = self.app.fullscreen();
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes()
            .with_title(self.app.title())
            .with_decorations(self.app.decorations())
            .with_fullscreen(self.fullscreen.then_some(Fullscreen::Borderless(None)));
        #[cfg(target_os = "linux")]
        {
            // Sets the Wayland app id; X11 reads the same name for WM_CLASS.
            use winit::platform::wayland::WindowAttributesExtWayland;
            let id = self.app.app_id();
            attrs = attrs.with_name(id.clone(), id);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((w, h)) = self.app.size() {
            attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(w, h));
        }
        // The page sizes the canvas with CSS.
        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            attrs = attrs.with_append(true);
        }
        let window = el
            .create_window(attrs)
            .unwrap_or_else(|e| startup_failed(&format!("can't create the window: {e}")));
        let window = Arc::new(window);
        let instance = self.instance.get_or_insert_with(|| {
            let make = |backends| {
                let mut desc = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(
                    el.owned_display_handle(),
                ));
                desc.backends = backends;
                wgpu::Instance::new(desc.with_env())
            };
            if cfg!(target_os = "android") {
                return make(wgpu::Backends::VULKAN);
            }
            // GL loads Mesa and LLVM (~130 MB) into the process, so it's only
            // the fallback for a machine without Vulkan, Metal or DX12.
            #[cfg(not(target_arch = "wasm32"))]
            {
                let primary = make(wgpu::Backends::PRIMARY);
                let all = wgpu::Backends::all();
                if !pollster::block_on(primary.enumerate_adapters(all)).is_empty() {
                    return primary;
                }
            }
            make(wgpu::Backends::all())
        });
        let size = window.inner_size().to_logical::<f32>(window.scale_factor());
        self.viewport = (size.width, size.height);
        let hdr = self.app.hdr();
        self.pending_renderer = Some(Box::pin(Renderer::new(
            instance.clone(),
            Box::new(window),
            hdr,
        )));
        self.poll_renderer();
    }

    fn user_event(&mut self, _: &ActiveEventLoop, (): ()) {}

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.flush_input();
        if super::quit_requested() {
            el.exit();
            return;
        }
        // Not in `user_event`: X11 drains those until none are left, so a wake
        // sent while handling one would starve redraws.
        if self.loop_waker.as_ref().is_some_and(|w| w.pending()) {
            self.woken();
        }
        let full = self.app.fullscreen();
        if full != self.fullscreen
            && let Some(r) = &self.renderer
        {
            r.window().set_fullscreen(full);
            self.fullscreen = full;
        }
        let now = Instant::now();
        if self.next_frame.is_some_and(|t| now >= t) {
            self.next_frame = None;
            if let Some(r) = &self.renderer {
                r.window().request_redraw();
            }
        }
        let timer = task::fire_timers(now);
        el.set_control_flow(match self.next_frame.into_iter().chain(timer).min() {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }

    // Android destroys the native window when backgrounded.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.renderer = None;
        self.pending_renderer = None;
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let scale = self.scale();
        match event {
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = wheel_delta(delta, scale);
                let (x, y) = self.wheel.unwrap_or_default();
                self.wheel = Some((x + dx, y + dy));
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32 / scale, position.y as f32 / scale);
                self.moved = true;
                return;
            }
            WindowEvent::Touch(t) if t.phase == TouchPhase::Moved => {
                let (x, y) = (t.location.x as f32 / scale, t.location.y as f32 / scale);
                self.touch(t.id, t.phase, x, y);
                return;
            }
            _ => {}
        }
        self.flush_input();
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => self.resized(size.width, size.height),
            // Not every platform follows it with a resize, e.g. for a
            // maximized window.
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some((w, h)) = self.renderer.as_ref().map(|r| r.window().size()) {
                    self.resized(w, h);
                }
            }
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::Occluded(o) => {
                if std::mem::replace(&mut self.occluded, o) && !o {
                    self.app.resumed();
                }
                if !o && let Some(r) = &self.renderer {
                    r.window().request_redraw();
                }
            }
            e => {
                self.input(e, scale);
            }
        }
    }
}

impl<A: App> Runtime<A> {
    /// Translates an input event; returns whether the UI took it: a widget
    /// stopped or captured the pointer, or holds keyboard focus.
    pub(super) fn input(&mut self, event: WindowEvent, scale: f32) -> bool {
        let took = match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32 / scale, position.y as f32 / scale);
                let (x, y) = self.cursor;
                self.mouse = true;
                self.dispatch(Event::PointerMove { x, y })
            }
            WindowEvent::CursorLeft { .. } => self.dispatch(Event::Leave),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let (x, y) = self.cursor;
                self.mouse = true;
                self.dispatch(match state {
                    ElementState::Pressed => Event::PointerDown { x, y },
                    ElementState::Released => Event::PointerUp { x, y },
                })
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                let (x, y) = self.cursor;
                self.dispatch(Event::ContextMenu { x, y })
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = wheel_delta(delta, scale);
                self.wheel(dx, dy)
            }
            WindowEvent::PinchGesture { delta, .. } => {
                let (x, y) = self.cursor;
                let scale = 1.0 + delta as f32;
                self.dispatch(Event::Pinch { x, y, scale })
            }
            WindowEvent::ModifiersChanged(m) => {
                self.mods = m.state();
                false
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key_pressed(&event.logical_key, event.text.as_deref());
                self.focused.is_some()
            }
            WindowEvent::Ime(Ime::Commit(t)) => {
                self.dispatch(Event::Text(t));
                self.focused.is_some()
            }
            WindowEvent::Ime(Ime::Preedit(t, caret)) => {
                let end = t.len();
                self.dispatch(Event::Compose(t));
                if end > 0 && caret != Some((end, end)) {
                    let caret = caret.map(|(a, b)| a.min(b)..a.max(b));
                    self.dispatch(Event::ComposeCaret(caret));
                }
                self.focused.is_some()
            }
            WindowEvent::Ime(Ime::Disabled) => {
                self.dispatch(Event::Compose(String::new()));
                false
            }
            WindowEvent::Touch(t) => {
                self.touch(
                    t.id,
                    t.phase,
                    t.location.x as f32 / scale,
                    t.location.y as f32 / scale,
                );
                false
            }
            _ => false,
        };
        took || self.captured.is_some()
    }

    /// Applies the resize and dispatches the moves and wheel turns held back
    /// since the last flush.
    pub(super) fn flush_input(&mut self) {
        self.apply_resize();
        if std::mem::take(&mut self.moved) {
            let (x, y) = self.cursor;
            self.mouse = true;
            self.dispatch(Event::PointerMove { x, y });
        }
        if let Some(before) = self.touch_moved.take() {
            let (x, y) = self.finger_pointer();
            self.dispatch(Event::PointerMove { x, y });
            if let (Some(a), Some(b)) = (before, self.spread())
                && a > 0.0
            {
                let (x, y) = self.midpoint();
                let scale = b / a;
                self.dispatch(Event::Pinch { x, y, scale });
            }
        }
        if let Some((dx, dy)) = self.wheel.take() {
            self.wheel(dx, dy);
        }
    }

    fn wheel(&mut self, mut dx: f32, mut dy: f32) -> bool {
        if self.mods.shift_key() && dx == 0.0 {
            (dx, dy) = (dy, 0.0);
        }
        let (x, y) = self.cursor;
        if self.mods.control_key() {
            let scale = (-dy / 200.0).exp();
            self.dispatch(Event::Pinch { x, y, scale })
        } else {
            self.dispatch(Event::Wheel { x, y, dx, dy })
        }
    }
}

fn wheel_delta(delta: MouseScrollDelta, scale: f32) -> (f32, f32) {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => (-x * 40.0, -y * 40.0),
        MouseScrollDelta::PixelDelta(p) => (-p.x as f32 / scale, -p.y as f32 / scale),
    }
}
