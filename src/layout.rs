use crate::idmap::IdMap;
use std::any::Any;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use web_time::Instant;

use taffy::util::ResolveOrZero;
use taffy::{
    AvailableSpace, Dimension, LengthPercentage, LengthPercentageAuto, NodeId, Position, Size,
    TaffyTree, compute_leaf_layout,
};

use crate::render::Rect;
use crate::runtime::task::Tasks;
use crate::text::Text;
use crate::widget::{BuildCx, Element, Layer, Placement, Scope, State, Widget};

pub(crate) struct Node<'a> {
    pub w: &'a dyn Widget,
    pub id: u64,
    pub parent: Option<usize>,
    /// One past the last descendant in pre-order.
    pub end: usize,
}

/// Taffy's result for a node: box relative to its parent's origin, plus the
/// extent of its children (scrollable content).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Measured {
    pub rect: Rect,
    pub content: Size<f32>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Placed {
    pub rect: Rect,
    pub clip: Rect,
    pub content: Size<f32>,
    pub inert: bool,
}

/// What placement reads from a widget, kept beside the flat tree so it runs
/// without walking the widgets.
#[derive(Clone, Copy)]
pub(crate) struct Kind {
    pub layer: Option<Layer>,
    pub clips: bool,
    pub inert: bool,
    pub scrolls: bool,
}

impl Kind {
    pub fn of(w: &dyn Widget) -> Self {
        Kind {
            layer: w.layer(),
            clips: w.clips(),
            inert: w.inert(),
            scrolls: w.scrolls(),
        }
    }
}

/// Pre-order flattening of the element tree, expanding stateful widgets and
/// starting or keeping their tasks.
pub(crate) fn flatten<'a>(
    root: &'a Element,
    states: &mut IdMap<State>,
    tasks: &mut Tasks,
) -> Vec<Node<'a>> {
    flatten_at(root, node_id(None, root, 0), Vec::new(), states, tasks)
}

/// The id of `e`, child `slot` of the node with id `parent`.
fn node_id(parent: Option<u64>, e: &Element, slot: u64) -> u64 {
    let mut h = DefaultHasher::new();
    parent.hash(&mut h);
    e.key.is_some().hash(&mut h);
    e.key.unwrap_or(slot).hash(&mut h);
    h.finish()
}

/// [`flatten`] of the subtree at `root`, whose id is `id`, below ancestors
/// that provide `provided`. Parents in the result are relative to `root`.
pub(crate) fn flatten_at<'a>(
    root: &'a Element,
    id: u64,
    provided: Vec<&'a dyn Any>,
    states: &mut IdMap<State>,
    tasks: &mut Tasks,
) -> Vec<Node<'a>> {
    struct Cx<'s, 'a> {
        states: &'s mut IdMap<State>,
        tasks: &'s mut Tasks,
        provided: Vec<&'a dyn Any>,
        out: Vec<Node<'a>>,
    }
    fn go<'a>(e: &'a Element, parent: Option<usize>, id: u64, cx: &mut Cx<'_, 'a>) {
        e.widget.expand(&mut BuildCx {
            id,
            state: cx.states.entry(id).or_default(),
            scope: Scope(&cx.provided),
            tasks: cx.tasks,
        });
        let i = cx.out.len();
        cx.out.push(Node {
            w: e.widget.as_ref(),
            id,
            parent,
            end: 0,
        });
        let provides = e.widget.provide().map(|v| cx.provided.push(v)).is_some();
        for (n, c) in e.widget.children().iter().enumerate() {
            go(c, Some(i), node_id(Some(id), c, n as u64), cx);
        }
        if provides {
            cx.provided.pop();
        }
        cx.out[i].end = cx.out.len();
    }
    let mut cx = Cx {
        states,
        tasks,
        provided,
        out: Vec::new(),
    };
    go(root, None, id, &mut cx);
    cx.out
}

/// [`flatten`] of a tree whose ids it already returned: same nodes, without
/// hashing ids, touching `states` or expanding.
pub(crate) fn walk<'a>(root: &'a Element, ids: &[u64]) -> Vec<Node<'a>> {
    fn go<'a>(e: &'a Element, parent: Option<usize>, ids: &[u64], out: &mut Vec<Node<'a>>) {
        let i = out.len();
        out.push(Node {
            w: e.widget.as_ref(),
            id: ids[i],
            parent,
            end: 0,
        });
        for c in e.widget.children() {
            go(c, Some(i), ids, out);
        }
        out[i].end = out.len();
    }
    let mut out = Vec::with_capacity(ids.len());
    go(root, None, ids, &mut out);
    debug_assert_eq!(out.len(), ids.len(), "tree changed without re-flattening");
    out
}

/// [`walk`] that leaves out the subtrees at the indices `skip` takes, as `None`.
pub(crate) fn walk_some<'a>(
    root: &'a Element,
    ids: &[u64],
    ends: &[usize],
    skip: impl Fn(usize) -> bool,
) -> Vec<Option<Node<'a>>> {
    struct Cx<'s, F> {
        ids: &'s [u64],
        ends: &'s [usize],
        skip: F,
    }
    fn go<'a, F: Fn(usize) -> bool>(
        e: &'a Element,
        i: usize,
        parent: Option<usize>,
        cx: &Cx<'_, F>,
        out: &mut [Option<Node<'a>>],
    ) {
        if (cx.skip)(i) {
            return;
        }
        out[i] = Some(Node {
            w: e.widget.as_ref(),
            id: cx.ids[i],
            parent,
            end: cx.ends[i],
        });
        let mut j = i + 1;
        for c in e.widget.children() {
            go(c, j, Some(i), cx, out);
            j = cx.ends[j];
        }
    }
    let mut out: Vec<Option<Node<'a>>> = (0..ids.len()).map(|_| None).collect();
    if !ids.is_empty() {
        go(root, 0, None, &Cx { ids, ends, skip }, &mut out);
    }
    out
}

/// Each node's box joined with those of its descendants, leaving out layers,
/// which ancestors don't clip.
pub(crate) fn subtree_bounds(placed: &[Placed], ends: &[usize], layers: &[usize]) -> Vec<Rect> {
    let mut layer = vec![false; placed.len()];
    layers.iter().for_each(|&l| layer[l] = true);
    let mut b: Vec<Rect> = placed.iter().map(|p| p.rect).collect();
    for i in (0..b.len()).rev() {
        let mut j = i + 1;
        while j < ends[i] {
            if !layer[j] {
                b[i] = b[i].union(&b[j]);
            }
            j = ends[j];
        }
    }
    b
}

/// The widgets at pre-order indices `at` (sorted), in that order, visiting
/// only subtrees that hold one; `ends[i]` is one past `i`'s last descendant.
pub(crate) fn walk_to<'a>(root: &'a Element, ends: &[usize], at: &[usize]) -> Vec<&'a dyn Widget> {
    fn go<'a>(
        e: &'a Element,
        i: usize,
        ends: &[usize],
        at: &[usize],
        out: &mut Vec<&'a dyn Widget>,
    ) {
        if at.binary_search(&i).is_ok() {
            out.push(e.widget.as_ref());
        }
        let mut j = i + 1;
        for c in e.widget.children() {
            let end = ends[j];
            if at
                .get(at.partition_point(|&t| t < j))
                .is_some_and(|&t| t < end)
            {
                go(c, j, ends, at, out);
            }
            j = end;
        }
    }
    let mut out = Vec::with_capacity(at.len());
    if !at.is_empty() {
        go(root, 0, ends, at, &mut out);
    }
    out
}

/// Paint order: pre-order, with each layer's subtree after everything it
/// covers. Input goes in reverse.
pub(crate) fn order(ends: &[usize], layers: &[usize]) -> Vec<usize> {
    let mut o: Vec<usize> = (0..ends.len()).collect();
    if layers.is_empty() {
        return o;
    }
    // How many layers each node is inside, itself included.
    let mut z = vec![0u32; ends.len()];
    for &l in layers {
        z[l..ends[l]].iter_mut().for_each(|z| *z += 1);
    }
    o.sort_by_key(|&i| z[i]);
    o
}

pub(crate) fn children(nodes: &[Node<'_>], i: usize) -> impl Iterator<Item = usize> {
    let end = nodes[i].end;
    let mut j = i + 1;
    std::iter::from_fn(move || {
        (j < end).then(|| {
            let c = j;
            j = nodes[c].end;
            c
        })
    })
}

/// [`children`] from the flat `ends` alone.
pub(crate) fn child_indices(ends: &[usize], i: usize) -> impl Iterator<Item = usize> {
    let end = ends[i];
    let mut j = i + 1;
    std::iter::from_fn(move || {
        (j < end).then(|| {
            let c = j;
            j = ends[c];
            c
        })
    })
}

/// Insets in logical px: top, right, bottom, left.
pub(crate) type Insets = [f32; 4];

struct Entry {
    node: NodeId,
    measure_key: u64,
    /// Rebuild that last saw this id; older entries are removed.
    seen: u32,
}

/// Taffy tree kept across rebuilds. Nodes are matched by id, and only those
/// whose style, children or measured content changed are marked dirty, so
/// taffy recomputes just their path to the root.
pub(crate) struct Layout {
    tree: TaffyTree<u64>,
    entries: IdMap<Entry>,
    /// Nodes for ids repeated within one tree (duplicate keys); they can't be
    /// matched across rebuilds, so they are rebuilt each time.
    spares: Vec<NodeId>,
    generation: u32,
}

impl Default for Layout {
    fn default() -> Self {
        // `place` rounds: taffy's own pass visits every node per layout.
        let mut tree = TaffyTree::new();
        tree.disable_rounding();
        Layout {
            tree,
            entries: IdMap::default(),
            spares: Vec::new(),
            generation: 0,
        }
    }
}

impl Layout {
    /// Flex layout via taffy. The root fills the viewport; `insets` (system
    /// bars) are added to its padding so backgrounds bleed edge to edge while
    /// content stays clear. Only needed when the tree or viewport changes.
    /// `stale` limits the style and children checks to those ranges and the
    /// root; the other nodes are as last time. `None` checks every node.
    pub(crate) fn measure(
        &mut self,
        nodes: &[Node<'_>],
        text: &Text,
        viewport: (f32, f32),
        insets: Insets,
        stale: Option<&[Range<usize>]>,
    ) -> Vec<Measured> {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        // Spares are dropped below and rebuilt from every node that has one.
        let check = match stale {
            Some(r) if self.spares.is_empty() => {
                let mut check = vec![false; nodes.len()];
                check[0] = true;
                for r in r {
                    check[r.clone()].fill(true);
                }
                check
            }
            _ => vec![true; nodes.len()],
        };
        let tree = &mut self.tree;
        for n in self.spares.drain(..) {
            tree.remove(n).unwrap();
        }
        let mut ids = vec![NodeId::from(0u64); nodes.len()];
        let mut index = IdMap::with_capacity_and_hasher(nodes.len(), Default::default());
        for i in (0..nodes.len()).rev() {
            let id = nodes[i].id;
            if !check[i]
                && let Some(e) = self.entries.get_mut(&id)
                && e.seen != generation
            {
                e.seen = generation;
                ids[i] = e.node;
                index.insert(id, i);
                continue;
            }
            let mut style = nodes[i].w.style();
            if i == 0 {
                style.size = Size {
                    width: Dimension::length(viewport.0),
                    height: Dimension::length(viewport.1),
                };
                let add = |p: LengthPercentage, inset: f32| {
                    LengthPercentage::length(
                        p.resolve_or_zero(Some(viewport.0), |_, _| 0.0) + inset,
                    )
                };
                let p = style.padding;
                style.padding = taffy::Rect {
                    top: add(p.top, insets[0]),
                    right: add(p.right, insets[1]),
                    bottom: add(p.bottom, insets[2]),
                    left: add(p.left, insets[3]),
                };
            }
            if let (Some(l), true) = (nodes[i].w.layer(), i > 0) {
                let at = match l {
                    Layer::Parent | Layer::Screen => [0.0; 4],
                    Layer::Window => insets,
                };
                style.position = match l {
                    Layer::Parent => Position::Absolute,
                    Layer::Window | Layer::Screen => Position::Fixed,
                };
                style.inset = taffy::Rect {
                    top: LengthPercentageAuto::length(at[0]),
                    right: LengthPercentageAuto::length(at[1]),
                    bottom: LengthPercentageAuto::length(at[2]),
                    left: LengthPercentageAuto::length(at[3]),
                };
            }
            // Parent layers are absolute, so their parent must be positioned.
            if style.position == Position::Static
                && children(nodes, i).any(|c| nodes[c].w.layer() == Some(Layer::Parent))
            {
                style.position = Position::Relative;
            }
            let kids: Vec<NodeId> = children(nodes, i).map(|c| ids[c]).collect();
            let (id, key) = (nodes[i].id, nodes[i].w.measure_key());
            ids[i] = match self.entries.get_mut(&id) {
                // taffy keeps the absolute boxes a node was the containing
                // block of once it turns into a leaf, and still visits them
                // when rounding; a fresh node starts without any.
                Some(e)
                    if e.seen != generation
                        && kids.is_empty()
                        && !tree.children(e.node).unwrap().is_empty() =>
                {
                    e.seen = generation;
                    e.measure_key = key;
                    tree.remove(e.node).unwrap();
                    e.node = tree.new_leaf_with_context(style, id).unwrap();
                    e.node
                }
                Some(e) if e.seen != generation => {
                    e.seen = generation;
                    if *tree.style(e.node).unwrap() != style {
                        tree.set_style(e.node, style).unwrap();
                    }
                    if tree.children(e.node).unwrap() != kids {
                        tree.set_children(e.node, &kids).unwrap();
                    }
                    if e.measure_key != key {
                        e.measure_key = key;
                        tree.mark_dirty(e.node).unwrap();
                    }
                    e.node
                }
                seen => {
                    let node = tree.new_leaf_with_context(style, id).unwrap();
                    tree.set_children(node, &kids).unwrap();
                    if seen.is_some() {
                        self.spares.push(node);
                    } else {
                        self.entries.insert(
                            id,
                            Entry {
                                node,
                                measure_key: key,
                                seen: generation,
                            },
                        );
                    }
                    node
                }
            };
            index.insert(id, i);
        }
        self.entries.retain(|_, e| {
            let live = e.seen == generation;
            if !live {
                tree.remove(e.node).unwrap();
            }
            live
        });
        let avail = Size {
            width: AvailableSpace::Definite(viewport.0),
            height: AvailableSpace::Definite(viewport.1),
        };
        tree.compute_layout_with_measure(ids[0], avail, |input, _, ctx, style| {
            compute_leaf_layout(
                input,
                style,
                |_, _| 0.0,
                |known, available| match ctx {
                    Some(id) => nodes[index[&*id]].w.measure(known, available, text),
                    None => Size::ZERO,
                },
            )
        })
        .unwrap();
        // Rounded as taffy would, from each box's unrounded place in the layout.
        let mut abs = vec![(0.0, 0.0); nodes.len()];
        let mut rects = Vec::with_capacity(nodes.len());
        for (i, n) in nodes.iter().enumerate() {
            let l = tree.layout(ids[i]).unwrap();
            let base = match (n.parent, n.w.layer()) {
                (None, _) => (0.0, 0.0),
                (Some(_), Some(Layer::Window | Layer::Screen)) => abs[0],
                (Some(p), _) => abs[p],
            };
            abs[i] = (base.0 + l.location.x, base.1 + l.location.y);
            rects.push(snap(
                base,
                Rect::new(l.location.x, l.location.y, l.size.width, l.size.height),
            ));
        }
        (0..nodes.len())
            .map(|i| Measured {
                rect: rects[i],
                content: children(nodes, i)
                    .filter(|&c| nodes[c].w.layer().is_none())
                    .fold(Size::ZERO, |s, c| Size {
                        width: s.width.max(rects[c].x + rects[c].w),
                        height: s.height.max(rects[c].y + rects[c].h),
                    }),
            })
            .collect()
    }
}

/// Absolute boxes from `measure`'s result, with scroll offsets and clips;
/// cheap enough to run on every redraw.
/// `scrollers` are the widgets whose kind `scrolls`, in index order.
pub(crate) fn place(
    ids: &[u64],
    ends: &[usize],
    kinds: &[Kind],
    scrollers: &[&dyn Widget],
    measured: &[Measured],
    states: &mut IdMap<State>,
    now: Instant,
) -> Vec<Placed> {
    let full = Rect::new(
        f32::MIN / 4.0,
        f32::MIN / 4.0,
        f32::MAX / 2.0,
        f32::MAX / 2.0,
    );
    let n = ids.len();
    let mut scrollers = scrollers.iter();
    let mut parents: Vec<usize> = Vec::new();
    let mut placed = vec![Placed::default(); n];
    let mut offsets = vec![None; n];
    // A parent layer's children rest in `rests[i]`, moved by `shifts[i]` to
    // stay in the window.
    let mut shifts = vec![(0.0, 0.0); n];
    let mut rests = vec![None; n];
    for i in 0..n {
        while parents.last().is_some_and(|&p| ends[p] <= i) {
            parents.pop();
        }
        let parent = parents.last().copied();
        parents.push(i);
        let (m, kind) = (measured[i], kinds[i]);
        let (origin, clip) = match (parent, kind.layer) {
            (None, _) => ((0.0, 0.0), full),
            // Taffy places layers relative to their containing block.
            (Some(p), Some(Layer::Parent)) => {
                // Hidden with its anchor when that is scrolled out of view.
                let anchor = placed[p].rect;
                let clip = match anchor.intersect(&placed[p].clip) {
                    v if v.w > 0.0 && v.h > 0.0 => placed[0].rect,
                    v => v,
                };
                ((anchor.x, anchor.y), clip)
            }
            (Some(_), Some(Layer::Window | Layer::Screen)) => {
                let w = placed[0].rect;
                ((w.x, w.y), w)
            }
            (Some(p), None) => {
                let pr = placed[p].rect;
                let (dx, dy) = offsets[p].unwrap_or((0.0, 0.0));
                let (sx, sy) = shifts[p];
                let clip = if offsets[p].is_some() && kinds[p].clips {
                    placed[p].clip.intersect(&rests[p].unwrap_or(pr))
                } else {
                    placed[p].clip
                };
                ((pr.x - dx + sx, pr.y - dy + sy), clip)
            }
        };
        placed[i] = Placed {
            rect: Rect::new(origin.0 + m.rect.x, origin.1 + m.rect.y, m.rect.w, m.rect.h),
            clip,
            content: m.content,
            inert: kind.inert || parent.is_some_and(|p| placed[p].inert),
        };
        let r = placed[i].rect;
        let mut at = Placement {
            clip: r,
            rest: r,
            anchor: r,
            content: m.content,
        };
        let rest = kind.layer.and_then(|layer| {
            let rest = child_indices(ends, i)
                .map(|c| measured[c].rect)
                .map(|c| Rect::new(r.x + c.x, r.y + c.y, c.w, c.h))
                .reduce(|a, b| a.union(&b))?;
            Some((layer, rest))
        });
        match (rest, parent) {
            (Some((Layer::Parent, rest)), Some(p)) => {
                let (sx, sy) = fit(placed[0].rect, r, rest);
                let rest = Rect::new(rest.x + sx, rest.y + sy, rest.w, rest.h);
                at = Placement {
                    clip: rest,
                    rest,
                    anchor: placed[p].rect,
                    content: m.content,
                };
                (shifts[i], rests[i]) = ((sx, sy), Some(rest));
            }
            (Some((_, rest)), _) => {
                at.rest = rest;
                at.anchor = placed[0].rect;
            }
            (None, _) => {}
        }
        if kind.scrolls {
            let w = scrollers.next().expect("a widget for each scroller");
            offsets[i] = w.scroll(states.entry(ids[i]).or_default(), at, now);
        }
    }
    placed
}

/// `r`, relative to a parent at `base`, on whole pixels: edges are rounded
/// where they fall in the layout, so sizes don't drift along a row.
fn snap(base: (f32, f32), r: Rect) -> Rect {
    let (x, y) = (base.0 + r.x, base.1 + r.y);
    Rect::new(
        x.round() - base.0.round(),
        y.round() - base.1.round(),
        (x + r.w).round() - x.round(),
        (y + r.h).round() - y.round(),
    )
}

/// How far to move `content`, floating at `anchor`, to keep it in `window`:
/// to the anchor's other side when it would leave at the top or bottom and
/// fits there, and sideways when it would leave at the left or right.
fn fit(window: Rect, anchor: Rect, content: Rect) -> (f32, f32) {
    let out = |y: f32| y < window.y || y + content.h > window.y + window.h;
    let mirrored = 2.0 * anchor.y + anchor.h - content.y - content.h;
    let dy = if out(content.y) && !out(mirrored) {
        mirrored - content.y
    } else {
        0.0
    };
    let right = window.x + window.w;
    let dx = if content.x + content.w > right {
        (right - content.x - content.w).max(window.x - content.x)
    } else {
        (window.x - content.x).max(0.0)
    };
    (dx, dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_flips_and_shifts_into_the_window() {
        let window = Rect::new(0.0, 0.0, 100.0, 100.0);
        let anchor = Rect::new(10.0, 80.0, 20.0, 10.0);
        let below = Rect::new(10.0, 94.0, 40.0, 30.0);
        assert_eq!(fit(window, anchor, below), (0.0, -48.0), "flips above");
        let above = Rect::new(10.0, 46.0, 40.0, 30.0);
        assert_eq!(fit(window, anchor, above), (0.0, 0.0), "already fits");
        let wide = Rect::new(80.0, 10.0, 40.0, 10.0);
        assert_eq!(fit(window, anchor, wide), (-20.0, 0.0), "shifts left");
        let huge = Rect::new(10.0, 94.0, 40.0, 300.0);
        assert_eq!(fit(window, anchor, huge).1, 0.0, "fits on neither side");
    }
    use crate::widgets::{Styled, column, row, spacer, stateful, text};

    fn place_nodes(nodes: &[Node<'_>], m: &[Measured], states: &mut IdMap<State>) -> Vec<Placed> {
        let ids: Vec<u64> = nodes.iter().map(|n| n.id).collect();
        let ends: Vec<usize> = nodes.iter().map(|n| n.end).collect();
        let kinds: Vec<Kind> = nodes.iter().map(|n| Kind::of(n.w)).collect();
        let scrollers: Vec<&dyn Widget> =
            nodes.iter().map(|n| n.w).filter(|w| w.scrolls()).collect();
        place(&ids, &ends, &kinds, &scrollers, m, states, Instant::now())
    }

    #[test]
    fn column_padding_gap_grow() {
        let root: Element = column([
            row([]).height(20.0).into(),
            spacer().grow(1.0).into(),
            row([]).height(30.0).into(),
        ])
        .padding(10.0)
        .gap(5.0)
        .into();
        let mut states = IdMap::default();
        let nodes = flatten(&root, &mut states, &mut Default::default());
        let m = Layout::default().measure(&nodes, &Text::default(), (100.0, 200.0), [0.0; 4], None);
        let p = place_nodes(&nodes, &m, &mut states);
        assert_eq!(p[0].rect, Rect::new(0.0, 0.0, 100.0, 200.0));
        assert_eq!(p[1].rect, Rect::new(10.0, 10.0, 80.0, 20.0));
        // 200 - 2*10 padding - 20 - 30 - 2*5 gap = 120
        assert_eq!(p[2].rect, Rect::new(10.0, 35.0, 80.0, 120.0));
        assert_eq!(p[3].rect, Rect::new(10.0, 160.0, 80.0, 30.0));
    }

    /// Window > column > [header, scroll of 10×50], 200 tall.
    fn nested_scroll(fill: bool) -> Rect {
        use crate::widgets::scroll;
        let rows = (0..10).map(|_| column([]).height(50.0).into());
        let list = scroll(column(rows));
        let list = if fill { list.fill() } else { list.grow(1.0) };
        let page = column([row([]).height(20.0).into(), list.into()]);
        let page = if fill { page.fill() } else { page.grow(1.0) };
        let root: Element = column([page.into()]).into();
        let mut states = IdMap::default();
        let nodes = flatten(&root, &mut states, &mut Default::default());
        let m = Layout::default().measure(&nodes, &Text::default(), (100.0, 200.0), [0.0; 4], None);
        place_nodes(&nodes, &m, &mut states)[3].rect
    }

    #[test]
    fn fill_bounds_a_nested_scroll() {
        assert_eq!(nested_scroll(true), Rect::new(0.0, 20.0, 100.0, 180.0));
        // grow alone lets the list's height push through every column.
        assert_eq!(nested_scroll(false).h, 500.0);
    }

    fn list(items: &[(u64, &str)]) -> Element {
        let rows = items.iter().map(|&(k, s)| {
            let r: Element = row([text(s).into(), spacer().grow(1.0).into()]).into();
            r.key(k)
        });
        column([column(rows).gap(4.0).into(), text("footer").into()])
            .padding(8.0)
            .into()
    }

    #[test]
    fn walk_matches_flatten() {
        let root: Element = column([
            list(&[(1, "a"), (2, "b")]),
            stateful(|_: &u8, _| row([text("x").into(), spacer().into()])).into(),
        ])
        .into();
        let mut states = IdMap::default();
        let flat = flatten(&root, &mut states, &mut Default::default());
        let ids: Vec<u64> = flat.iter().map(|n| n.id).collect();
        let walked = walk(&root, &ids);
        let shape = |ns: &[Node]| {
            ns.iter()
                .map(|n| (n.id, n.parent, n.end))
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(&walked), shape(&flat));
    }

    #[test]
    fn container_left_empty_by_a_removed_layer_lays_out() {
        use crate::widgets::popup;
        let t = Text::default();
        let mut kept = Layout::default();
        for kids in [vec![popup(text("menu")).into()], vec![]] {
            let root: Element = column([row(kids).into()]).into();
            let mut states = IdMap::default();
            let nodes = flatten(&root, &mut states, &mut Default::default());
            kept.measure(&nodes, &t, (300.0, 400.0), [0.0; 4], None);
        }
    }

    #[test]
    fn kept_tree_matches_fresh_layout() {
        let steps: [&[(u64, &str)]; 6] = [
            &[(1, "a"), (2, "bb"), (3, "ccc")],
            &[(1, "a"), (2, "a much longer label"), (3, "ccc")],
            &[(3, "ccc"), (1, "a")],
            &[(3, "ccc"), (4, "new"), (1, "a"), (5, "x")],
            &[(4, "dup"), (4, "dup"), (1, "a")],
            &[],
        ];
        let text = Text::default();
        let mut kept = Layout::default();
        for (n, items) in steps.iter().enumerate() {
            let root = list(items);
            let mut states = IdMap::default();
            let nodes = flatten(&root, &mut states, &mut Default::default());
            let got = kept.measure(&nodes, &text, (300.0, 400.0), [0.0; 4], None);
            let want = Layout::default().measure(&nodes, &text, (300.0, 400.0), [0.0; 4], None);
            assert_eq!(got, want, "step {n}");
        }
        assert_eq!(
            kept.tree.total_node_count(),
            kept.entries.len() + kept.spares.len()
        );
    }
}
