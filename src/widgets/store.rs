use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Builder, Seen, watch};
use crate::Notifier;
use crate::widget::{Element, EventCx};

/// App state that handlers, timers and worker threads all change: each
/// `update` rebuilds the views made with [`Store::view`]. Use it when
/// something besides a handler writes the state; local UI state that only
/// handlers touch belongs in `stateful`.
#[doc = example!("store")]
pub struct Store<T> {
    value: Arc<Mutex<T>>,
    notifier: Notifier,
}

impl<T> Clone for Store<T> {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            notifier: self.notifier.clone(),
        }
    }
}

impl<T: 'static> Store<T> {
    /// Holds `value`, with no view yet.
    pub fn new(value: T) -> Self {
        Self {
            value: Arc::new(Mutex::new(value)),
            notifier: Notifier::new(),
        }
    }

    /// Reads the state; don't hold the guard across an `update`.
    pub fn lock(&self) -> MutexGuard<'_, T> {
        self.value.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the state and rebuilds its views, from any thread.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        f(&mut self.lock());
        self.notifier.notify();
    }

    /// A subtree built from the state, rebuilt after each `update`.
    pub fn view<E: Into<Element>>(&self, build: impl Fn(&T) -> E + 'static) -> Builder<Seen> {
        let store = self.clone();
        watch(&self.notifier, move || build(&store.lock()))
    }

    /// Notified on each `update`: pass it to [`watch_all`](super::watch_all)
    /// with others to rebuild on this store's changes and theirs.
    pub fn notifier(&self) -> &Notifier {
        &self.notifier
    }

    /// A handler that applies `f`, e.g. `on_click(store.with(|m| m.n += 1))`.
    pub fn with(&self, f: impl Fn(&mut T) + 'static) -> impl Fn(&mut EventCx) + Clone + 'static {
        let (store, f) = (self.clone(), std::rc::Rc::new(f));
        move |_: &mut EventCx| store.update(|v| f(v))
    }

    /// A handler that writes a reported value, e.g.
    /// `on_change(store.set(|m, v| m.query = v))`.
    pub fn set<V: 'static>(
        &self,
        f: impl Fn(&mut T, V) + 'static,
    ) -> impl Fn(&mut EventCx, V) + Clone + 'static {
        let (store, f) = (self.clone(), std::rc::Rc::new(f));
        move |_: &mut EventCx, v: V| store.update(|s| f(s, v))
    }
}
