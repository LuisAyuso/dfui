//! Random trees and edits, checked after every step for what must hold on any
//! tree. `DFUI_STRESS_SEEDS=n` runs more seeds, `DFUI_STRESS_SEED=s` replays one.

use super::*;
use crate::idmap::IdSet;
use crate::widgets::{
    Snapshot, Styled, button, column, future_builder, row, stateful_with, stream_builder, text,
    text_input, watch,
};
use std::cell::RefCell;
use std::fmt::Write;
use std::rc::Rc;

/// xorshift64*: replayable from its seed, no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A subtree whose contents an edit replaces, rebuilt alone by its watch.
struct Slot {
    n: crate::Notifier,
    child: RefCell<Spec>,
}

#[derive(Clone)]
enum Spec {
    Col(Vec<Spec>),
    Row(Vec<Spec>),
    Keyed(u64, Box<Spec>),
    Counter,
    Input,
    Label,
    Future(u64),
    Stream(u64),
    Watch(Rc<Slot>),
}

impl Spec {
    fn random(r: &mut Rng, depth: u32) -> Spec {
        // Siblings' keys are distinct, as dfui asks.
        let kids = |r: &mut Rng| {
            let mut used = Vec::new();
            let kids = (0..r.below(4)).map(|_| match Spec::random(r, depth + 1) {
                Spec::Keyed(k, s) if used.contains(&k) => *s,
                s => {
                    if let Spec::Keyed(k, _) = s {
                        used.push(k);
                    }
                    s
                }
            });
            kids.collect()
        };
        // Few kinds and few uids, so edits often put a widget where another was.
        match r.below(if depth >= 3 { 5 } else { 10 }) {
            0 => Spec::Counter,
            1 => Spec::Input,
            2 => Spec::Label,
            3 => Spec::Future(r.below(3)),
            4 => Spec::Stream(r.below(3)),
            5 => Spec::Col(kids(r)),
            6 => Spec::Row(kids(r)),
            7 => Spec::Keyed(r.below(3), Box::new(Spec::random(r, depth + 1))),
            _ => Spec::Watch(Rc::new(Slot {
                n: crate::Notifier::new(),
                child: RefCell::new(Spec::random(r, depth + 1)),
            })),
        }
    }

    /// What dfui keys a node's identity on besides its parent's: its type.
    fn ty(&self) -> &'static str {
        match self {
            Spec::Col(_) | Spec::Row(_) => "container",
            Spec::Keyed(_, s) => s.ty(),
            Spec::Counter => "stateful",
            Spec::Input => "input",
            Spec::Label => "label",
            Spec::Future(_) => "future",
            Spec::Stream(_) => "stream",
            Spec::Watch(_) => "watch",
        }
    }

    fn slots(&self, out: &mut Vec<Rc<Slot>>) {
        match self {
            Spec::Col(c) | Spec::Row(c) => c.iter().for_each(|s| s.slots(out)),
            Spec::Keyed(_, s) => s.slots(out),
            Spec::Watch(w) => {
                out.push(w.clone());
                w.child.borrow().slots(out);
            }
            _ => {}
        }
    }
}

thread_local! {
    static WRONG: RefCell<Vec<String>> = RefCell::default();
}

fn wrong(s: String) {
    WRONG.with(|w| w.borrow_mut().push(s));
}

/// The child at `slot` of the node at `path`: the identity dfui should give it.
fn path_of(path: &str, s: &Spec, slot: usize) -> String {
    match s {
        Spec::Keyed(k, _) => format!("{path}/{}:k{k}", s.ty()),
        _ => format!("{path}/{}:{slot}", s.ty()),
    }
}

/// Builds `s`, at identity `path`. Each stateful and builder checks that the
/// state it is handed was made for a node with its identity.
fn build(s: &Spec, path: String) -> Element {
    let kids = |c: &[Spec]| -> Vec<Element> {
        c.iter().enumerate().map(|(i, s)| build(s, path_of(&path, s, i))).collect()
    };
    match s {
        Spec::Col(c) => column(kids(c)).into(),
        Spec::Row(c) => row(kids(c)).into(),
        Spec::Keyed(k, s) => build(s, path).key(*k),
        Spec::Label => text("label").height(12.0).into(),
        Spec::Input => text_input("in").on_change(|_, _| {}).height(20.0).into(),
        Spec::Counter => {
            let p = path.clone();
            stateful_with(
                move || (p, 0u32),
                move |(made, taps): &(String, u32), h| {
                    if *made != path {
                        wrong(format!("state of {made} handed to {path}"));
                    }
                    button(text(format!("{taps}")))
                        .on_click(h.with(|s| s.1 += 1))
                        .height(20.0)
                },
            )
            .into()
        }
        &Spec::Future(uid) => future_builder(
            uid,
            move |_| std::future::ready(uid),
            move |s: &Snapshot<Option<u64>>| {
                if s.data.is_some_and(|v| v != uid) {
                    wrong(format!("future {uid} at {path} shows {:?}", s.data));
                }
                text("future").height(12.0)
            },
        )
        .into(),
        &Spec::Stream(uid) => stream_builder(
            uid,
            move |_| futures_util::stream::iter([uid, uid]),
            move |s: &Snapshot<Vec<u64>>| {
                if s.data.iter().any(|v| *v != uid) {
                    wrong(format!("stream {uid} at {path} shows {:?}", s.data));
                }
                text("stream").height(12.0)
            },
        )
        .into(),
        Spec::Watch(w) => {
            let w2 = w.clone();
            watch(&w.n, move || {
                let c = w2.child.borrow();
                build(&c, path_of(&path, &c, 0))
            })
            .into()
        }
    }
}

struct Stress(Rc<Slot>);

impl App for Stress {
    fn view(&self) -> Element {
        build(&Spec::Watch(self.0.clone()), "root".into())
    }
}

/// What must hold after any step: bookkeeping matches the tree.
fn check(rt: &mut Runtime<Stress>) -> Result<(), String> {
    if let Some(w) = WRONG.with(|w| w.borrow_mut().pop()) {
        return Err(w);
    }
    let live: IdSet = rt.ids.iter().copied().collect();
    if live.len() != rt.ids.len() {
        return Err("two nodes share an id".into());
    }
    if let Some(id) = rt.states.keys().find(|id| !live.contains(id)) {
        return Err(format!("state of a gone node {id:x}"));
    }
    if let Some(id) = rt.tasks.keys().find(|id| !live.contains(id)) {
        return Err(format!("task of a gone node {id:x}"));
    }
    let fresh = crate::layout::flatten(&rt.root, &mut IdMap::default(), &mut Tasks::default());
    if fresh.iter().map(|n| n.id).ne(rt.ids.iter().copied())
        || fresh.iter().map(|n| n.end).ne(rt.ends.iter().copied())
    {
        return Err("partial rebuilds left ids or ends unlike a full flatten".into());
    }
    if let Some(f) = rt.focused {
        let i = rt.ids.iter().position(|&id| id == f).ok_or("focus on a gone node")?;
        if fresh[i].w.focus().is_none() {
            return Err("focus on a widget that takes none".into());
        }
    }
    Ok(())
}

fn run(seed: u64, steps: usize) -> Result<(), String> {
    let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let root = Rc::new(Slot {
        n: crate::Notifier::new(),
        child: RefCell::new(Spec::random(&mut r, 0)),
    });
    let mut rt = Runtime::new(Stress(root.clone()));
    rt.viewport = (200.0, 200.0);
    let mut log = String::new();
    for step in 0..steps {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            rt.relayout();
            match r.below(6) {
                0 | 1 => {
                    let mut slots = Vec::new();
                    Spec::Watch(root.clone()).slots(&mut slots);
                    let w = &slots[r.below(slots.len() as u64) as usize];
                    *w.child.borrow_mut() = Spec::random(&mut r, 1);
                    w.n.notify();
                    rt.woken();
                    "edit"
                }
                2 | 3 => {
                    let (x, y) = (r.below(200) as f32, r.below(200) as f32);
                    rt.dispatch(Event::PointerDown { x, y });
                    rt.dispatch(Event::PointerUp { x, y });
                    rt.woken();
                    "tap"
                }
                4 => {
                    rt.woken();
                    "wake"
                }
                _ => {
                    rt.rebuild();
                    rt.drive();
                    "rebuild"
                }
            }
        }));
        match res {
            Ok(a) => {
                let _ = write!(log, "{a} ");
                check(&mut rt).map_err(|e| format!("seed {seed}, step {step}: {e}\n  {log}"))?;
            }
            Err(p) => {
                let msg = p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()));
                return Err(format!("seed {seed}, step {step}: panicked {msg:?}\n  {log}"));
            }
        }
    }
    Ok(())
}

#[test]
fn random_trees_and_edits_keep_the_bookkeeping() {
    let env = |k| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let seeds = match env("DFUI_STRESS_SEED") {
        Some(s) => s..s + 1,
        None => 0..env("DFUI_STRESS_SEEDS").unwrap_or(200),
    };
    let failed: Vec<String> = seeds.filter_map(|s| run(s, 60).err()).collect();
    assert!(
        failed.is_empty(),
        "{} seeds failed, first:\n{}",
        failed.len(),
        failed[0]
    );
}
