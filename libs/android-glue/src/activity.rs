//! Android event loop on android-activity directly: unlike winit's, it
//! returns on `onDestroy` and can run again when the activity is recreated
//! in the same process.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use dfui::platform::{Driver, Host};
use dfui::{App, Event, Instant, Key, Keyboard, wgpu};
use winit::event::TouchPhase;
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};
use winit::platform::android::activity::input::{
    InputEvent, KeyAction, KeyEvent, KeyMapChar, Keycode, MetaState, MotionAction,
};
use winit::platform::android::activity::ndk::native_window::NativeWindow;
use winit::platform::android::activity::{AndroidApp, InputStatus, MainEvent, PollEvent, ndk_sys};
use winit::raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use crate::editor::{self, Edit};

struct Window {
    app: AndroidApp,
    native: NativeWindow,
    redraw: Rc<Cell<bool>>,
}

impl Host for Window {
    fn surface(
        &self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError> {
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
            raw_window_handle: RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(
                self.native.ptr().cast(),
            )),
        };
        // SAFETY: `Renderer` drops the surface before this window, whose
        // `NativeWindow` holds a reference to the ANativeWindow.
        unsafe { instance.create_surface_unsafe(target) }
    }
    fn size(&self) -> (u32, u32) {
        (self.native.width() as u32, self.native.height() as u32)
    }
    fn scale(&self) -> f32 {
        self.app
            .config()
            .density()
            .map_or(1.0, |d| d as f32 / 160.0)
    }
    fn request_redraw(&self) {
        self.redraw.set(true);
    }
    fn set_ime(&self, keyboard: Option<Keyboard>) {
        editor::set_keyboard(&self.app, keyboard);
    }
    fn insets(&self) -> [i32; 4] {
        crate::insets(&self.app)
    }
    fn has_clipboard(&self) -> bool {
        true
    }
    fn get_clipboard(&self) -> Option<String> {
        crate::clipboard::get(&self.app)
    }
    fn has_clipboard_text(&self) -> bool {
        crate::clipboard::has_text(&self.app)
    }
    fn set_clipboard(&self, text: &str) {
        crate::clipboard::set(&self.app, text);
    }
}

pub(crate) fn run<A: App>(app: A, android: AndroidApp) {
    let waker = android.create_waker();
    let mut drv = Driver::new(app, move || waker.wake());
    editor::install(&android);
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc.with_env());
    let redraw = Rc::new(Cell::new(false));
    let mut light = None;
    let mut destroyed = false;
    let mut opened = false;
    while !destroyed {
        let due = drv.due();
        let timeout = if redraw.get() && drv.attached() {
            Some(Duration::ZERO)
        } else {
            due.map(|t| t.saturating_duration_since(Instant::now()))
        };
        android.poll_events(timeout, |ev| match ev {
            PollEvent::Main(MainEvent::InitWindow { .. }) => {
                if std::mem::replace(&mut opened, true) {
                    drv.app().resumed();
                }
                if let Some(native) = android.native_window() {
                    let window = Window {
                        app: android.clone(),
                        native,
                        redraw: redraw.clone(),
                    };
                    drv.attach(instance.clone(), Box::new(window));
                }
            }
            // The window is gone once this callback returns.
            PollEvent::Main(MainEvent::TerminateWindow { .. }) => drv.detach(),
            PollEvent::Main(MainEvent::WindowResized { .. } | MainEvent::ConfigChanged { .. }) => {
                if let Some(n) = android.native_window() {
                    drv.resized(n.width() as u32, n.height() as u32);
                }
            }
            PollEvent::Main(MainEvent::RedrawNeeded { .. }) => redraw.set(true),
            PollEvent::Main(MainEvent::InsetsChanged { .. }) => drv.insets_changed(),
            PollEvent::Main(MainEvent::Destroy) => destroyed = true,
            _ => {}
        });
        if let Ok(mut events) = android.input_events_iter() {
            while events.next(|ev| input(&mut drv, &android, ev)) {}
        }
        drv.flush_input();
        for edit in editor::take() {
            match edit {
                Edit::Text(s) => drv.event(Event::Text(s)),
                Edit::Delete(units) => drv.event(Event::Key(Key::DeleteBefore(units))),
            };
        }
        // A wake can arrive as any event, not only `PollEvent::Wake`; missing
        // one would leave the waker pending and silence it for good.
        drv.woken();
        if drv.attached() && redraw.take() {
            drv.paint();
            let bg = drv.app().background();
            let l = 0.299 * bg.r + 0.587 * bg.g + 0.114 * bg.b > 0.5;
            if light != Some(l) {
                light = Some(l);
                crate::set_light_bars(&android, l);
            }
        }
    }
    editor::uninstall();
}

/// Unhandled events (Back, volume) get the system's default behavior.
fn input<A: App>(drv: &mut Driver<A>, app: &AndroidApp, ev: &InputEvent) -> InputStatus {
    match ev {
        InputEvent::MotionEvent(m) => {
            let phase = match m.action() {
                MotionAction::Down | MotionAction::PointerDown => TouchPhase::Started,
                MotionAction::Up | MotionAction::PointerUp => TouchPhase::Ended,
                MotionAction::Move => TouchPhase::Moved,
                MotionAction::Cancel => TouchPhase::Cancelled,
                _ => return InputStatus::Unhandled,
            };
            let pointers: Vec<_> = match phase {
                TouchPhase::Started | TouchPhase::Ended => {
                    vec![m.pointer_at_index(m.pointer_index())]
                }
                _ => m.pointers().collect(),
            };
            for p in pointers {
                drv.touch(p.pointer_id() as u64, phase, p.x(), p.y());
            }
            InputStatus::Handled
        }
        InputEvent::KeyEvent(k) if k.action() == KeyAction::Down => {
            let meta = k.meta_state();
            let mut mods = ModifiersState::empty();
            mods.set(ModifiersState::SHIFT, meta.shift_on());
            mods.set(ModifiersState::CONTROL, meta.ctrl_on());
            mods.set(ModifiersState::ALT, meta.alt_on());
            if k.key_code() == Keycode::Back {
                drv.flush_input();
                return match drv.event(Event::Back) {
                    true => InputStatus::Handled,
                    false => InputStatus::Unhandled,
                };
            }
            let named = match k.key_code() {
                Keycode::Del => Some(NamedKey::Backspace),
                Keycode::ForwardDel => Some(NamedKey::Delete),
                Keycode::DpadLeft => Some(NamedKey::ArrowLeft),
                Keycode::DpadRight => Some(NamedKey::ArrowRight),
                Keycode::DpadUp => Some(NamedKey::ArrowUp),
                Keycode::DpadDown => Some(NamedKey::ArrowDown),
                Keycode::DpadCenter | Keycode::Enter | Keycode::NumpadEnter => {
                    Some(NamedKey::Enter)
                }
                Keycode::PageUp | Keycode::ButtonL1 | Keycode::ButtonL2 => Some(NamedKey::PageUp),
                Keycode::PageDown | Keycode::ButtonR1 | Keycode::ButtonR2 => {
                    Some(NamedKey::PageDown)
                }
                Keycode::MoveHome => Some(NamedKey::Home),
                Keycode::MoveEnd => Some(NamedKey::End),
                _ => None,
            };
            let key: WKey = match named {
                Some(n) => WKey::Named(n),
                None => match char_of(app, k) {
                    Some(c) => WKey::Character(c.to_string().into()),
                    None => return InputStatus::Unhandled,
                },
            };
            let text = match &key {
                WKey::Character(c) => Some(c.to_string()),
                _ => None,
            };
            drv.key(&key, text.as_deref(), mods);
            InputStatus::Handled
        }
        _ => InputStatus::Unhandled,
    }
}

/// The key's character ignoring Ctrl, so shortcuts still see their letter.
// ponytail: dead keys (combining accents) are dropped; combine them via KeyCharacterMap.getDeadChar if hardware keyboards need it.
fn char_of(app: &AndroidApp, k: &KeyEvent) -> Option<char> {
    let ctrl = ndk_sys::AMETA_CTRL_ON | ndk_sys::AMETA_CTRL_LEFT_ON | ndk_sys::AMETA_CTRL_RIGHT_ON;
    let meta = MetaState(k.meta_state().0 & !ctrl);
    let lookup = |device: i32| {
        let map = app.device_key_character_map(device).ok()?;
        match map.get(k.key_code(), meta).ok()? {
            KeyMapChar::Unicode(c) => Some(c),
            _ => None,
        }
    };
    // Some physical keyboards (the emulator's host keyboard among them) map to nothing; the
    // virtual keyboard's map (-1) always exists and covers the standard keys.
    lookup(k.device_id()).or_else(|| lookup(-1))
}
