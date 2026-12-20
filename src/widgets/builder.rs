use std::cell::{Cell, OnceCell};
use std::future::Future;
use std::hash::Hash;
use std::task::{Context, Poll};

use futures_core::Stream;
use taffy::{FlexDirection, Style};

use super::Styled;
use crate::runtime::task::{Notifier, Task};
use crate::widget::{BuildCx, Element, Scope, State, Widget};

/// What an async source has produced so far, and whether it has finished.
#[derive(Default)]
pub struct Snapshot<T> {
    /// Everything received so far: the stream's items, or the future's value.
    pub data: T,
    /// The source has finished; `data` won't change until it restarts.
    pub done: bool,
}

const DRAIN_LIMIT: usize = 1024;

type Source<S> = Box<dyn FnMut(&mut Context, &mut S) -> (bool, bool)>;
type Start<S> = Box<dyn FnOnce(Scope) -> Source<S>>;

/// Subtree built from the state an async source writes. The source starts on
/// first build, restarts with fresh state when `deps` change, and is dropped
/// (cancelled) with the widget.
pub struct Builder<S> {
    deps: u64,
    start: Cell<Option<Start<S>>>,
    build: Box<dyn Fn(&S) -> Element>,
    child: OnceCell<[Element; 1]>,
    style: Style,
}

/// Rebuilds from a stream's items, collected into `S` (a `Vec`, `String`, ...).
/// `stream` gets the providers in scope.
#[doc = example!("stream_builder")]
pub fn stream_builder<St, S, E>(
    deps: impl Hash,
    stream: impl FnOnce(Scope) -> St + 'static,
    build: impl Fn(&Snapshot<S>) -> E + 'static,
) -> Builder<Snapshot<S>>
where
    St: Stream + 'static,
    S: Default + Extend<St::Item> + 'static,
    E: Into<Element>,
{
    builder(deps, build, move |scope| {
        let mut st = Box::pin(stream(scope));
        Box::new(move |cx: &mut Context, snap: &mut Snapshot<S>| {
            let mut changed = false;
            // Drains what's ready, so a burst costs one rebuild; the limit
            // keeps a stream that never runs dry from taking the UI thread.
            for _ in 0..DRAIN_LIMIT {
                match st.as_mut().poll_next(cx) {
                    Poll::Ready(Some(item)) => {
                        snap.data.extend([item]);
                        changed = true;
                    }
                    Poll::Ready(None) => {
                        snap.done = true;
                        return (true, true);
                    }
                    Poll::Pending => return (changed, false),
                }
            }
            cx.waker().wake_by_ref();
            (changed, false)
        })
    })
}

/// Rebuilds once `future` resolves. `future` gets the providers in scope.
#[doc = example!("future_builder")]
pub fn future_builder<F, E>(
    deps: impl Hash,
    future: impl FnOnce(Scope) -> F + 'static,
    build: impl Fn(&Snapshot<Option<F::Output>>) -> E + 'static,
) -> Builder<Snapshot<Option<F::Output>>>
where
    F: Future + 'static,
    E: Into<Element>,
{
    builder(deps, build, move |scope| {
        let mut f = Box::pin(future(scope));
        Box::new(
            move |cx: &mut Context, snap: &mut Snapshot<Option<F::Output>>| match f
                .as_mut()
                .poll(cx)
            {
                Poll::Ready(v) => {
                    snap.data = Some(v);
                    snap.done = true;
                    (true, true)
                }
                Poll::Pending => (false, false),
            },
        )
    })
}

/// Rebuilds `build`'s subtree each time `notifier` is notified, from any
/// thread. Unlike a stream, it can't run dry: restarts and several watchers
/// of one notifier all keep working.
#[doc = example!("watch")]
pub fn watch<E: Into<Element>>(
    notifier: &Notifier,
    build: impl Fn() -> E + 'static,
) -> Builder<Seen> {
    watch_all(&[notifier], build)
}

/// [`watch`] for several notifiers: rebuilds when any of them is notified,
/// e.g. a store's and a background worker's.
pub fn watch_all<E: Into<Element>>(
    notifiers: &[&Notifier],
    build: impl Fn() -> E + 'static,
) -> Builder<Seen> {
    let ns: Vec<Notifier> = notifiers.iter().map(|&n| n.clone()).collect();
    let ids: Vec<_> = ns.iter().map(|n| n.id()).collect();
    builder(
        ids,
        move |_: &Seen| build(),
        move |_| {
            Box::new(move |cx: &mut Context, seen: &mut Seen| {
                // Versions only grow, so their sum changes whenever one does.
                let v = ns
                    .iter()
                    .fold(0u64, |a, n| a.wrapping_add(n.poll_version(cx)));
                let changed = v != seen.0;
                seen.0 = v;
                (changed, false)
            })
        },
    )
}

/// The notifier version a [`watch`] last built from.
#[derive(Default)]
pub struct Seen(u64);

fn builder<S: Default + 'static, E: Into<Element>>(
    deps: impl Hash,
    build: impl Fn(&S) -> E + 'static,
    start: impl FnOnce(Scope) -> Source<S> + 'static,
) -> Builder<S> {
    Builder {
        deps: crate::idmap::hash(deps),
        start: Cell::new(Some(Box::new(start))),
        build: Box::new(move |s| build(s).into()),
        child: OnceCell::new(),
        style: Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    }
}

impl<S: Default + 'static> From<Builder<S>> for Element {
    fn from(w: Builder<S>) -> Self {
        Element::new(w)
    }
}

impl<S> Styled for Builder<S> {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl<S: Default + 'static> Widget for Builder<S> {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn expand(&self, cx: &mut BuildCx) {
        cx.task = cx.offered.take();
        let stale = cx.task.as_ref().is_none_or(|t| t.deps != self.deps);
        if stale && let Some(start) = self.start.take() {
            *cx.state.get::<S>() = S::default();
            let mut source = start(cx.scope);
            let poll = move |c: &mut Context, st: &mut State| source(c, st.get::<S>());
            cx.task = Some(Task {
                deps: self.deps,
                poll: Some(Box::new(poll)),
                polled: false,
            });
        }
        self.child
            .get_or_init(|| [(self.build)(cx.state.get::<S>())]);
    }
    fn children(&self) -> &[Element] {
        self.child.get().map_or(&[], |c| c.as_slice())
    }
    fn children_mut(&mut self) -> &mut [Element] {
        self.child.get_mut().map_or(&mut [], |c| c.as_mut_slice())
    }
    fn unexpand(&mut self) {
        self.child.take();
    }
}
