//! Random trees and edits, checked after every step for what must hold on any
//! tree. proptest shrinks a failure to a small tree and few steps and keeps
//! it in `proptest-regressions/`; `PROPTEST_CASES=n` runs more cases.

use super::*;
use crate::idmap::IdSet;
use crate::widgets::{
    Overlays, Snapshot, Styled, button, column, dialog, future_builder, list, offstage, overlays,
    popup, row, scroll, stateful_with, stream_builder, text, text_input, watch,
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
    /// A key, as a `u64` or, when `true`, as an [`OtherKey`].
    Keyed(u64, bool, Box<Spec>),
    /// A `OneOf2` arm, 0 or 1.
    Arm(u8, Box<Spec>),
    Counter,
    Input,
    /// A text field of several lines.
    Notes,
    Label,
    Future(u64),
    Stream(u64),
    Watch(Box<Spec>),
    /// A virtualized `list`, rows by model key; a repeated key is dropped.
    List(Vec<(u64, Spec)>),
    Scroll(Box<Spec>),
    /// A `popup` in the tree, open or closed.
    Popup(bool, Box<Spec>),
    /// A button that shows a dialog through `Handle<Overlays>`.
    Dialog(Box<Spec>),
}

#[derive(Clone, Debug)]
enum Step {
    /// Replaces the child of a watch, picked by index among the live ones.
    Edit(usize, Spec),
    /// Hides or shows the child of a watch, picked as for `Edit`.
    Hide(usize),
    Tap(u8, u8),
    /// A press at (x, y) dragged by (dx, dy), by a finger or the mouse, which
    /// can take a scrollbar; let go, or left down.
    Drag((u8, u8), (i8, i8), bool, bool),
    /// A wheel tick at (x, y), scrolling by `dy` × 10 px.
    Wheel(u8, u8, i8),
    /// The clock moves on by `ms` × 4 ms, then a frame paints.
    Frame(u8),
    /// Typed into the focused field.
    Type(char),
    Key(StepKey),
    /// Tab, forward or back.
    Tab(bool),
    Back,
    Wake,
    Rebuild,
}

#[derive(Clone, Copy, Debug)]
enum StepKey {
    Backspace,
    Left,
    Enter,
    Up,
    Down,
    Home,
    End,
    SelectAll,
}

/// Few kinds and few uids, so edits often put a widget where another was.
fn spec() -> impl Strategy<Value = Spec> {
    let leaf = prop_oneof![
        Just(Spec::Counter),
        Just(Spec::Input),
        Just(Spec::Notes),
        Just(Spec::Label),
        (0..3u64).prop_map(Spec::Future),
        (0..3u64).prop_map(Spec::Stream),
    ];
    leaf.prop_recursive(3, 24, 3, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(Spec::Col),
            vec(inner.clone(), 0..4).prop_map(Spec::Row),
            (0..3u64, any::<bool>(), inner.clone()).prop_map(|(k, o, s)| Spec::Keyed(
                k,
                o,
                Box::new(s)
            )),
            (0..2u8, inner.clone()).prop_map(|(a, s)| Spec::Arm(a, Box::new(s))),
            inner.clone().prop_map(|s| Spec::Watch(Box::new(s))),
            vec((0..8u64, inner.clone()), 0..10).prop_map(Spec::List),
            inner.clone().prop_map(|s| Spec::Scroll(Box::new(s))),
            (any::<bool>(), inner.clone()).prop_map(|(o, s)| Spec::Popup(o, Box::new(s))),
            inner.prop_map(|s| Spec::Dialog(Box::new(s))),
        ]
    })
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        2 => (any::<usize>(), spec()).prop_map(|(i, s)| Step::Edit(i, s)),
        1 => any::<usize>().prop_map(Step::Hide),
        2 => (0..200u8, 0..200u8).prop_map(|(x, y)| Step::Tap(x, y)),
        2 => ((0..200u8, 0..200u8), any::<(i8, i8)>(), any::<bool>(), any::<bool>())
            .prop_map(|(at, by, mouse, up)| Step::Drag(at, by, mouse, up)),
        1 => (0..200u8, 0..200u8, -5..5i8).prop_map(|(x, y, d)| Step::Wheel(x, y, d)),
        2 => (0..100u8).prop_map(Step::Frame),
        1 => prop_oneof![Just('a'), Just('ü'), Just(' '), Just('א'), Just('\n')].prop_map(Step::Type),
        2 => prop_oneof![
            Just(StepKey::Backspace),
            Just(StepKey::Left),
            Just(StepKey::Enter),
            Just(StepKey::Up),
            Just(StepKey::Down),
            Just(StepKey::Home),
            Just(StepKey::End),
            Just(StepKey::SelectAll),
        ]
        .prop_map(Step::Key),
        1 => any::<bool>().prop_map(Step::Tab),
        1 => Just(Step::Back),
        1 => Just(Step::Wake),
        1 => Just(Step::Rebuild),
    ]
}

/// A subtree whose contents an edit replaces, rebuilt alone by its watch,
/// which shows it through `offstage`.
struct Slot {
    n: crate::Notifier,
    child: RefCell<Node>,
    hidden: std::cell::Cell<bool>,
}

/// [`Spec`] made live: watches get a notifier and a child edits can replace.
enum Node {
    Col(Vec<Node>),
    Row(Vec<Node>),
    Keyed(u64, bool, Box<Node>),
    Arm(u8, Box<Node>),
    Counter,
    Input,
    Notes,
    Label,
    Future(u64),
    Stream(u64),
    Watch(Rc<Slot>),
    List(Rc<Vec<Row>>),
    Scroll(Box<Node>),
    Popup(bool, Box<Node>),
    Dialog(Rc<Node>),
}

#[derive(Clone)]
struct Row {
    key: u64,
    /// Rows before this one with the same key.
    nth: usize,
    node: Rc<Node>,
}

impl crate::model::Keyed for Row {
    fn key(&self) -> u64 {
        self.key
    }
}

impl Node {
    fn new(s: &Spec) -> Node {
        let kids = |c: &[Spec]| c.iter().map(Node::new).collect();
        match s {
            Spec::Col(c) => Node::Col(kids(c)),
            Spec::Row(c) => Node::Row(kids(c)),
            Spec::Keyed(k, o, s) => Node::Keyed(*k, *o, Box::new(Node::new(s))),
            Spec::Arm(a, s) => Node::Arm(*a, Box::new(Node::new(s))),
            Spec::Counter => Node::Counter,
            Spec::Input => Node::Input,
            Spec::Notes => Node::Notes,
            Spec::Label => Node::Label,
            Spec::Future(u) => Node::Future(*u),
            Spec::Stream(u) => Node::Stream(*u),
            Spec::Watch(s) => Node::Watch(slot(s)),
            Spec::List(items) => {
                let mut rows: Vec<Row> = Vec::new();
                for (key, s) in items {
                    let nth = rows.iter().filter(|r| r.key == *key).count();
                    let node = Rc::new(Node::new(s));
                    rows.push(Row {
                        key: *key,
                        nth,
                        node,
                    });
                }
                Node::List(Rc::new(rows))
            }
            Spec::Scroll(s) => Node::Scroll(Box::new(Node::new(s))),
            Spec::Popup(o, s) => Node::Popup(*o, Box::new(Node::new(s))),
            Spec::Dialog(s) => Node::Dialog(Rc::new(Node::new(s))),
        }
    }

    /// What dfui keys a node's identity on besides its parent's: its type and
    /// the arms around it.
    fn ty(&self) -> String {
        match self {
            Node::Col(_) | Node::Row(_) => "container".into(),
            Node::Keyed(_, _, s) => s.ty(),
            Node::Arm(a, s) => format!("{}#{a}", s.ty()),
            Node::Counter => "stateful".into(),
            Node::Input => "input".into(),
            Node::Notes => "notes".into(),
            Node::Label => "label".into(),
            Node::Future(_) => "future".into(),
            Node::Stream(_) => "stream".into(),
            Node::Watch(_) => "watch".into(),
            Node::List(_) => "list".into(),
            Node::Scroll(_) => "scroll".into(),
            Node::Popup(..) => "popup".into(),
            Node::Dialog(_) => "button".into(),
        }
    }

    /// The outermost key, which is the one an element keeps.
    fn key(&self) -> Option<String> {
        match self {
            Node::Keyed(k, false, _) => Some(format!("k{k}")),
            Node::Keyed(k, true, _) => Some(format!("o{k}")),
            Node::Arm(_, s) => s.key(),
            _ => None,
        }
    }

    fn slots(&self, out: &mut Vec<Rc<Slot>>) {
        match self {
            Node::Col(c) | Node::Row(c) => c.iter().for_each(|s| s.slots(out)),
            Node::Keyed(_, _, s) | Node::Arm(_, s) | Node::Scroll(s) | Node::Popup(_, s) => {
                s.slots(out)
            }
            Node::Dialog(s) => s.slots(out),
            Node::Watch(w) => {
                out.push(w.clone());
                w.child.borrow().slots(out);
            }
            Node::List(rows) => rows.iter().for_each(|r| r.node.slots(out)),
            _ => {}
        }
    }
}

fn slot(s: &Spec) -> Rc<Slot> {
    Rc::new(Slot {
        n: crate::Notifier::new(),
        child: RefCell::new(Node::new(s)),
        hidden: Default::default(),
    })
}

thread_local! {
    static WRONG: RefCell<Vec<String>> = RefCell::default();
    static HOST: std::cell::Cell<Option<crate::Handle<Overlays>>> = const { std::cell::Cell::new(None) };
    /// Dialogs shown so far: each one is new content with its own state.
    static SHOWN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn wrong(s: String) {
    WRONG.with(|w| w.borrow_mut().push(s));
}

#[derive(Hash)]
struct OtherKey(u64);

/// The child at `slot` of the node at `path`: the identity dfui should give it.
/// `repeat` counts the siblings before it with its type and key.
fn path_of(path: &str, s: &Node, slot: usize, repeat: usize) -> String {
    match s.key() {
        Some(k) => format!("{path}/{}:{k}~{repeat}", s.ty()),
        None => format!("{path}/{}:{slot}", s.ty()),
    }
}

/// Builds `s`, at identity `path`. Each stateful and builder checks that the
/// state it is handed was made for a node with its identity.
fn build(s: &Node, path: String) -> Element {
    let kids = |c: &[Node]| -> Vec<Element> {
        let mut seen = Vec::new();
        let mut kid = |(i, s): (usize, &Node)| {
            let id = (s.ty(), s.key());
            let repeat = seen.iter().filter(|x| **x == id).count();
            seen.push(id);
            build(s, path_of(&path, s, i, repeat))
        };
        c.iter().enumerate().map(&mut kid).collect()
    };
    match s {
        Node::Col(c) => column(kids(c)).into(),
        Node::Row(c) => row(kids(c)).into(),
        Node::Keyed(k, false, s) => build(s, path).key(*k),
        Node::Keyed(k, true, s) => build(s, path).key(OtherKey(*k)),
        Node::Arm(0, s) => crate::OneOf2::<_, Element>::A(build(s, path)).into(),
        Node::Arm(_, s) => crate::OneOf2::<Element, _>::B(build(s, path)).into(),
        Node::Label => text("label").height(12.0).into(),
        Node::Input => {
            let p = path.clone();
            stateful_with(
                move || (p, String::new()),
                move |(made, value): &(String, String), h| {
                    if *made != path {
                        wrong(format!("input state of {made} handed to {path}"));
                    }
                    text_input(value.clone())
                        .on_change(h.set(|s, v| s.1 = v))
                        .height(20.0)
                },
            )
            .into()
        }
        Node::Notes => {
            let p = path.clone();
            stateful_with(
                move || (p, String::new(), ()),
                move |(made, value, _): &(String, String, ()), h| {
                    if *made != path {
                        wrong(format!("notes of {made} handed to {path}"));
                    }
                    text_input(value.clone())
                        .lines(1..=2)
                        .on_change(h.set(|s, v| s.1 = v))
                        .width(60.0)
                },
            )
            .into()
        }
        Node::Scroll(s) => scroll(build(s, path_of(&path, s, 0, 0)))
            .height(50.0)
            .into(),
        Node::Popup(open, s) => {
            let inner = path_of(&format!("{path}/popup"), s, 0, 0);
            popup(build(s, inner)).open(*open).into()
        }
        Node::Dialog(s) => {
            let s = s.clone();
            button(text("dialog"))
                .on_click(move |cx| {
                    let s = s.clone();
                    let host = HOST.get().expect("built under the overlays host");
                    let n = SHOWN.replace(SHOWN.get() + 1);
                    host.show(cx, move |shown| {
                        let inner = path_of(&format!("dialog{n}"), &s, 0, 0);
                        dialog(build(&s, inner)).on_dismiss(move |cx| shown.close(cx))
                    });
                })
                .height(20.0)
                .into()
        }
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
        Node::List(rows) => list(rows.clone(), move |r: &Row| {
            // A list builds a column of spacers and a slot per row, keyed by its key.
            let at = format!("{path}/container:0/slot:k{}~{}", r.key, r.nth);
            build(&r.node, path_of(&at, &r.node, 0, 0))
        })
        .height(60.0)
        .into(),
        Node::Watch(w) => {
            let w2 = w.clone();
            watch(&w.n, move || {
                let c = w2.child.borrow();
                let at = format!("{path}/offstage:0");
                offstage(w2.hidden.get(), build(&c, path_of(&at, &c, 0, 0)))
            })
            .into()
        }
    }
}

struct Stress(Rc<Slot>);

impl App for Stress {
    fn view(&self) -> Element {
        let root = self.0.clone();
        overlays(move |h| {
            HOST.set(Some(h));
            build(&Node::Watch(root.clone()), "root".into())
        })
        .into()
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
        let i = rt
            .ids
            .iter()
            .position(|&id| id == f)
            .ok_or("focus on a gone node")?;
        if fresh[i].w.focus().is_none() {
            return Err("focus on a widget that takes none".into());
        }
        if rt.placed.get(i).is_some_and(|p| p.inert) {
            return Err("focus on a hidden widget".into());
        }
    }
    Ok(())
}

fn run(root: &Spec, steps: &[Step]) -> Result<(), TestCaseError> {
    WRONG.with(|w| w.borrow_mut().clear());
    let root = slot(root);
    task::set_clock(Some(Instant::now()));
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
            &Step::Hide(k) => {
                let mut slots = Vec::new();
                Node::Watch(root.clone()).slots(&mut slots);
                let w = &slots[k % slots.len()];
                w.hidden.set(!w.hidden.get());
                w.n.notify();
                rt.woken();
            }
            &Step::Tap(x, y) => {
                let (x, y) = (x as f32, y as f32);
                rt.dispatch(Event::PointerDown { x, y });
                rt.dispatch(Event::PointerUp { x, y });
                rt.woken();
            }
            &Step::Drag((x, y), (dx, dy), mouse, up) => {
                let (x, y) = (x as f32, y as f32);
                rt.mouse = mouse;
                rt.dispatch(Event::PointerDown { x, y });
                for part in [0.5, 1.0] {
                    let (x, y) = (x + dx as f32 * part, y + dy as f32 * part);
                    rt.dispatch(Event::PointerMove { x, y });
                }
                if up {
                    let (x, y) = (x + dx as f32, y + dy as f32);
                    rt.dispatch(Event::PointerUp { x, y });
                }
                rt.mouse = false;
                rt.woken();
            }
            &Step::Wheel(x, y, dy) => {
                let (x, y) = (x as f32, y as f32);
                rt.dispatch(Event::Wheel {
                    x,
                    y,
                    dx: 0.0,
                    dy: dy as f32 * 10.0,
                });
            }
            &Step::Frame(ms) => {
                let t = task::now() + std::time::Duration::from_millis(ms as u64 * 4);
                task::set_clock(Some(t));
                task::fire_timers(t);
                rt.woken();
                rt.reposition();
                rt.scene(&mut false);
                rt.rebuild_if_due();
            }
            &Step::Type(c) => {
                rt.dispatch(Event::Text(c.to_string()));
                rt.woken();
            }
            Step::Key(k) => {
                let k = match k {
                    StepKey::Backspace => Key::Backspace,
                    StepKey::Left => Key::Left,
                    StepKey::Enter => Key::Enter,
                    StepKey::Up => Key::Up,
                    StepKey::Down => Key::Down,
                    StepKey::Home => Key::Home,
                    StepKey::End => Key::End,
                    StepKey::SelectAll => Key::SelectAll,
                };
                rt.dispatch(Event::Key(k));
                rt.woken();
            }
            &Step::Tab(forward) => rt.tab(forward),
            Step::Back => {
                rt.dispatch(Event::Back);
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
    task::set_clock(None);
    Ok(())
}

proptest! {
    #[test]
    fn random_trees_and_edits_keep_the_bookkeeping(root in spec(), steps in vec(step(), 1..60)) {
        run(&root, &steps)?;
    }
}

/// Cases that failed once, spelled out: a saved seed makes another tree
/// whenever the strategies above change.
#[test]
fn trees_that_failed_before() {
    let watch = |s| Spec::Watch(Box::new(s));
    let keyed = |k, other, s| Spec::Keyed(k, other, Box::new(s));
    let edits = |edits: Vec<Spec>| edits.into_iter().map(|s| Step::Edit(0, s)).collect();
    let cases: [(Spec, Vec<Step>); 4] = [
        (
            watch(Spec::Input),
            vec![Step::Tap(0, 0), Step::Edit(0, Spec::Future(0))],
        ),
        (
            Spec::Counter,
            edits(vec![
                Spec::Row(vec![Spec::Counter]),
                Spec::Arm(0, Box::new(Spec::Col(vec![Spec::Counter]))),
            ]),
        ),
        (
            Spec::Counter,
            edits(vec![Spec::Row(vec![
                keyed(0, false, Spec::Label),
                keyed(0, false, Spec::Label),
            ])]),
        ),
        (
            Spec::Counter,
            edits(vec![
                keyed(2, true, Spec::Counter),
                keyed(2, false, Spec::Counter),
            ]),
        ),
    ];
    for (root, steps) in cases {
        run(&root, &steps).unwrap_or_else(|e| panic!("{e}: {root:?} {steps:?}"));
    }
}
