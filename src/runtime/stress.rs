//! Random trees and edits, checked after every step for what must hold on any
//! tree. proptest shrinks a failure to a small tree and few steps and keeps
//! it in `proptest-regressions/`; `PROPTEST_CASES=n` runs more cases.

use super::*;
use crate::idmap::IdSet;
use crate::widgets::{
    Snapshot, Styled, button, column, future_builder, row, stateful_with, stream_builder, text,
    text_input, watch,
};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use std::cell::RefCell;
use std::rc::Rc;

/// A generated tree: plain data, so proptest can print and shrink it.
#[derive(Clone, Debug)]
enum Spec {
    Col(Vec<Spec>),
    Row(Vec<Spec>),
    Keyed(u64, Box<Spec>),
    /// A `OneOf2` arm, 0 or 1.
    Arm(u8, Box<Spec>),
    Counter,
    Input,
    Label,
    Future(u64),
    Stream(u64),
    Watch(Box<Spec>),
}

#[derive(Clone, Debug)]
enum Step {
    /// Replaces the child of a watch, picked by index among the live ones.
    Edit(usize, Spec),
    Tap(u8, u8),
    Wake,
    Rebuild,
}

/// Few kinds and few uids, so edits often put a widget where another was.
fn spec() -> impl Strategy<Value = Spec> {
    let leaf = prop_oneof![
        Just(Spec::Counter),
        Just(Spec::Input),
        Just(Spec::Label),
        (0..3u64).prop_map(Spec::Future),
        (0..3u64).prop_map(Spec::Stream),
    ];
    leaf.prop_recursive(3, 24, 3, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(Spec::Col),
            vec(inner.clone(), 0..4).prop_map(Spec::Row),
            (0..3u64, inner.clone()).prop_map(|(k, s)| Spec::Keyed(k, Box::new(s))),
            (0..2u8, inner.clone()).prop_map(|(a, s)| Spec::Arm(a, Box::new(s))),
            inner.prop_map(|s| Spec::Watch(Box::new(s))),
        ]
    })
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        2 => (any::<usize>(), spec()).prop_map(|(i, s)| Step::Edit(i, s)),
        2 => (0..200u8, 0..200u8).prop_map(|(x, y)| Step::Tap(x, y)),
        1 => Just(Step::Wake),
        1 => Just(Step::Rebuild),
    ]
}

/// A subtree whose contents an edit replaces, rebuilt alone by its watch.
struct Slot {
    n: crate::Notifier,
    child: RefCell<Node>,
}

/// [`Spec`] made live: watches get a notifier and a child edits can replace.
enum Node {
    Col(Vec<Node>),
    Row(Vec<Node>),
    Keyed(u64, Box<Node>),
    Arm(u8, Box<Node>),
    Counter,
    Input,
    Label,
    Future(u64),
    Stream(u64),
    Watch(Rc<Slot>),
}

impl Node {
    fn new(s: &Spec) -> Node {
        // Siblings' keys are distinct, as dfui asks: a repeat is left out.
        let kids = |c: &[Spec]| {
            let mut used = Vec::new();
            let kids = c.iter().map(Node::new);
            kids.filter(|n| n.key().is_none_or(|k| !used.contains(&(k, n.ty())) && {
                used.push((k, n.ty()));
                true
            }))
            .collect()
        };
        match s {
            Spec::Col(c) => Node::Col(kids(c)),
            Spec::Row(c) => Node::Row(kids(c)),
            Spec::Keyed(k, s) => Node::Keyed(*k, Box::new(Node::new(s))),
            Spec::Arm(a, s) => Node::Arm(*a, Box::new(Node::new(s))),
            Spec::Counter => Node::Counter,
            Spec::Input => Node::Input,
            Spec::Label => Node::Label,
            Spec::Future(u) => Node::Future(*u),
            Spec::Stream(u) => Node::Stream(*u),
            Spec::Watch(s) => Node::Watch(slot(s)),
        }
    }

    /// What dfui keys a node's identity on besides its parent's: its type and
    /// the arms around it.
    fn ty(&self) -> String {
        match self {
            Node::Col(_) | Node::Row(_) => "container".into(),
            Node::Keyed(_, s) => s.ty(),
            Node::Arm(a, s) => format!("{}#{a}", s.ty()),
            Node::Counter => "stateful".into(),
            Node::Input => "input".into(),
            Node::Label => "label".into(),
            Node::Future(_) => "future".into(),
            Node::Stream(_) => "stream".into(),
            Node::Watch(_) => "watch".into(),
        }
    }

    /// The outermost key, which is the one an element keeps.
    fn key(&self) -> Option<u64> {
        match self {
            Node::Keyed(k, _) => Some(*k),
            Node::Arm(_, s) => s.key(),
            _ => None,
        }
    }

    fn slots(&self, out: &mut Vec<Rc<Slot>>) {
        match self {
            Node::Col(c) | Node::Row(c) => c.iter().for_each(|s| s.slots(out)),
            Node::Keyed(_, s) | Node::Arm(_, s) => s.slots(out),
            Node::Watch(w) => {
                out.push(w.clone());
                w.child.borrow().slots(out);
            }
            _ => {}
        }
    }
}

fn slot(s: &Spec) -> Rc<Slot> {
    Rc::new(Slot {
        n: crate::Notifier::new(),
        child: RefCell::new(Node::new(s)),
    })
}

thread_local! {
    static WRONG: RefCell<Vec<String>> = RefCell::default();
}

fn wrong(s: String) {
    WRONG.with(|w| w.borrow_mut().push(s));
}

/// The child at `slot` of the node at `path`: the identity dfui should give it.
fn path_of(path: &str, s: &Node, slot: usize) -> String {
    match s.key() {
        Some(k) => format!("{path}/{}:k{k}", s.ty()),
        None => format!("{path}/{}:{slot}", s.ty()),
    }
}

/// Builds `s`, at identity `path`. Each stateful and builder checks that the
/// state it is handed was made for a node with its identity.
fn build(s: &Node, path: String) -> Element {
    let kids = |c: &[Node]| -> Vec<Element> {
        c.iter().enumerate().map(|(i, s)| build(s, path_of(&path, s, i))).collect()
    };
    match s {
        Node::Col(c) => column(kids(c)).into(),
        Node::Row(c) => row(kids(c)).into(),
        Node::Keyed(k, s) => build(s, path).key(*k),
        Node::Arm(0, s) => crate::OneOf2::<_, Element>::A(build(s, path)).into(),
        Node::Arm(_, s) => crate::OneOf2::<Element, _>::B(build(s, path)).into(),
        Node::Label => text("label").height(12.0).into(),
        Node::Input => text_input("in").on_change(|_, _| {}).height(20.0).into(),
        Node::Counter => {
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
        &Node::Future(uid) => future_builder(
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
        &Node::Stream(uid) => stream_builder(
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
        Node::Watch(w) => {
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
        build(&Node::Watch(self.0.clone()), "root".into())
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

fn run(root: &Spec, steps: &[Step]) -> Result<(), TestCaseError> {
    WRONG.with(|w| w.borrow_mut().clear());
    let root = slot(root);
    let mut rt = Runtime::new(Stress(root.clone()));
    rt.viewport = (200.0, 200.0);
    for (i, s) in steps.iter().enumerate() {
        rt.relayout();
        match s {
            Step::Edit(k, spec) => {
                let mut slots = Vec::new();
                Node::Watch(root.clone()).slots(&mut slots);
                let w = &slots[k % slots.len()];
                *w.child.borrow_mut() = Node::new(spec);
                w.n.notify();
                rt.woken();
            }
            &Step::Tap(x, y) => {
                let (x, y) = (x as f32, y as f32);
                rt.dispatch(Event::PointerDown { x, y });
                rt.dispatch(Event::PointerUp { x, y });
                rt.woken();
            }
            Step::Wake => rt.woken(),
            Step::Rebuild => {
                rt.rebuild();
                rt.drive();
            }
        }
        check(&mut rt).map_err(|e| TestCaseError::fail(format!("after step {i}: {e}")))?;
    }
    Ok(())
}

proptest! {
    #[test]
    fn random_trees_and_edits_keep_the_bookkeeping(root in spec(), steps in vec(step(), 1..60)) {
        run(&root, &steps)?;
    }
}
