/// The system clipboard on desktop; an in-app one on the web, in tests and
/// on a backend whose `Host` has no clipboard of its own.
#[derive(Default)]
pub(super) struct Clipboard {
    /// Keeps to the text below, off the system's clipboard.
    private: bool,
    text: Option<String>,
    #[cfg(not(any(test, target_os = "android", target_arch = "wasm32")))]
    sys: Option<arboard::Clipboard>,
}

impl Clipboard {
    /// One that only this app sees, for a headless [`Bench`](crate::Bench).
    pub fn private() -> Self {
        Clipboard {
            private: true,
            ..Clipboard::default()
        }
    }

    pub fn get(&mut self) -> Option<String> {
        match self.private {
            true => self.text.clone(),
            false => self.shared_get(),
        }
    }

    pub fn set(&mut self, t: String) {
        match self.private {
            true => self.text = Some(t),
            false => self.shared_set(t),
        }
    }
}

#[cfg(not(any(test, target_os = "android", target_arch = "wasm32")))]
impl Clipboard {
    fn sys(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.sys.is_none() {
            self.sys = arboard::Clipboard::new()
                .inspect_err(|e| log::warn!("clipboard unavailable: {e}"))
                .ok();
        }
        self.sys.as_mut()
    }

    fn shared_get(&mut self) -> Option<String> {
        self.sys()?.get_text().ok()
    }

    fn shared_set(&mut self, t: String) {
        if let Some(c) = self.sys()
            && let Err(e) = c.set_text(t)
        {
            log::warn!("clipboard write failed: {e}");
        }
    }
}

#[cfg(any(test, target_os = "android", target_arch = "wasm32"))]
impl Clipboard {
    fn shared_get(&mut self) -> Option<String> {
        self.text.clone()
    }

    fn shared_set(&mut self, t: String) {
        self.text = Some(t);
    }
}
