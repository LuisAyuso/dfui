# Flattened tree

How the runtime turns the `Element` tree into the flat node list that layout,
paint and dispatch work on, and how that list is cached between rebuilds.
For the overall frame loop, see `architecture.md`.

## Flattening

Layout, paint and dispatch all walk the same flat, pre-order `Vec<Node>`
(`layout.rs`). Indices line up with `Runtime::measured` and `Runtime::placed`,
so node `i`'s box is `placed[i]`.

```
  Element tree                              Vec<Node>  (pre-order)
                                            i  id     parent  end  w
  column ─┬─ scroll ── column ─┬─ card 1    0  a3f…   -       N    &column
          │                    ├─ card 2    1  91c…   0       N    &scroll
          │                    └─ …         2  0d7…   1       N    &column
                                            3  e40…   2       9    &card 1
                                            4  …      3       5    …
```

`end` is one past the node's last descendant, so a subtree is `i..end` and
the next sibling starts at `end`.

`flatten` builds this from scratch. For every node it:

1. hashes (parent id, widget type, key or child slot) into the node's `id`
   (see [Identity](#identity)),
2. looks up or creates the node's `State` slot (a second hash),
3. calls `Widget::expand`, which builds a `stateful` subtree from its state,
4. pushes a `Node` that borrows the widget from the tree.

The hashing is the expensive part. At 1000 cards (about 11k nodes) one
`flatten` takes about 450 µs on desktop.

## Identity

A node's id is all the runtime knows about which node is which across
rebuilds: its state, task, focus, press and hover are kept by id. So the id
must change exactly when the node becomes a different one.

An id hashes the parent's id, the widget's Rust type (and the `OneOf` arms
around it), and the key or child slot. A key is hashed with its own type,
so `.key(Header)` and `.key(RowId(0))` never match. Siblings with the same
type and key would get one id; instead each repeat after the first gets its
own, by its order among the repeats, and debug builds warn once. Without the type, a `watch` replaced by a `stateful` at the same slot
kept the same id, and with it the watch's task (which wrote its own state
over the stateful's) and focus on a label that replaced an input.

How other frameworks decide the same:

| Framework | Same node when | Otherwise |
|---|---|---|
| React | same element type and key at that position | unmount: state, effects, refs dropped |
| Flutter | `Widget.canUpdate`: same `runtimeType` and `key` | element and `State` disposed, new ones made |
| Iced | same widget `tag` (`TypeId` of its state) in `Tree::diff` | fresh state |
| SwiftUI | same position in the view's static type, so each `if` branch is its own identity; `.id()` overrides | state reset |
| Compose | same call site in the slot table (compiler-made group keys), so branches differ; `key()` overrides | `remember`ed values forgotten |
| dfui | same widget type, `OneOf` arm, and key or slot under the same parent | fresh state, task dropped, focus moved |

dfui sits with React and Flutter. Two widgets of the same type in the
two branches of an `if` (two `stateful<i32>`s on two screens) are the same
node and share state, where SwiftUI and Compose would reset it. Returning
the branches as `OneOf2::A`/`B` (as Xilem's `OneOf`) makes the arm part of
the id, decided by the variant at compile time, with no node added.

`src/runtime/stress.rs` checks this on random trees: it builds trees of
containers, keys of two types (repeats included), `OneOf` arms, statefuls,
inputs, watches, builders, lists, scrolls, popups and dialogs, applies
random edits, taps, wheel ticks, typing, keys, Tab, Back, frames on a test
clock, wakes and full rebuilds, and after each step checks that every
stateful gets state made for its identity, every builder shows only its own
source's data, no state or task outlives its node, focus is on a live
focusable node, ids are unique, and partial rebuilds leave the same ids and
ends as a full flatten. Content inside overlays gets only the bookkeeping
checks, since overlays build it inside their own widgets. It runs on proptest, which shrinks a failure to a
small tree and few steps (the focus bug above shrinks to an input, a tap and
an edit) and replays it from `proptest-regressions/` on later runs.
`PROPTEST_CASES=n` runs more cases.

## The id cache

The tree only changes on a rebuild (below). Hover, press, scroll and caret
frames reuse the same tree, yet each one used to flatten it up to three times:

```
  wheel tick ──► dispatch ──► flatten          (find targets)
                    └─► reposition ──► flatten (place)
  redraw ──────────────────► scene ──► flatten (paint)
```

Now the runtime flattens once per tree and keeps only the ids
(`Runtime::ids`). Every other pass calls `walk`, which follows `children()`
in the same pre-order and pairs each widget with `ids[i]`. It rebuilds
`parent` and `end` along the way, so they don't need caching:

```
  App::view ─► set_root ─► flatten once ─► ids: Vec<u64>
                                             │
               dispatch ──── walk_to(root, ends, targets) ┤
               relayout ──── walk_to(root, ends, rebuilt) ┤
               reposition ── walk_to(root, ends, scrollers) ┤
               scene ─────── walk_some(root, ids, ends, off) ┘
```

The widget references themselves can't be cached: `Node` borrows from
`root`, and `Runtime` owns `root`, so storing nodes would make the struct
borrow from itself. Re-walking costs a pointer chase per node, about 15% of
a `flatten`.

## Invalidation

There's no per-entry eviction. `ids` is one value: the ids of the current
`root`. The tree's shape changes in two places, and both fix `ids` (and
`ends`, `order`, `rank`, `layers`) before returning:

- `Runtime::set_root` replaces the whole tree, from `App::view`: at the
  start, for new insets, and for `Embedded::update`. It re-flattens.
- `Runtime::rebuild_dirty` rebuilds the subtrees of the nodes whose state
  changed: the `stateful` a handler updated, the builder whose task
  produced, the list that asked while painting.

Hover, press, scroll and caret change state and positions, never the shape.

## Partial rebuild

`stateful`, builders and `list` build their children in `expand` behind a
`OnceCell`. A rebuild of node `i`:

1. finds its path of child slots from `ends`, walks it with
   `Widget::children_mut` and calls `Widget::unexpand`, which empties the
   cell;
2. walks the same path again to collect what the ancestors `provide`;
3. runs `flatten_at` on the node with its old id, which expands it from the
   current state;
4. drops the state and tasks of old ids that are gone, splices the new ids
   and ends in, and shifts the ends after it and those of its ancestors;
   `Layout::splice` does the same to the taffy node it keeps per index, so
   the next layout checks only the rebuilt ranges.

Dirty nodes inside another dirty node's subtree are skipped, and the rest
go back to front, so indices still to do keep their place. Paint `order`
comes from `ends` and `layers` alone. A widget on the path without
`children_mut` (a custom container) makes it a full rebuild.

The rest of the tree is kept as built, which is right as long as views read
changing data only inside the closure of the `stateful` or builder that
owns it: a clone captured elsewhere isn't re-read.

Layout checks styles only in the rebuilt ranges and the root (whose size
is the viewport). Without a rebuild no style can change, so a relayout
for a resize checks just the root.

## Measured

`cargo bench --bench cpu`, desktop, before → after:

| Bench | 10 cards | 100 cards | 1000 cards |
|-------|----------|-----------|------------|
| `frame/pointer_move` (dispatch only) | 6.6 → 2.5 µs | 61 → 24 µs | 653 → 282 µs |
| `frame/scroll` (dispatch + place + paint) | 47 → 36 µs | 453 → 343 µs | 5.49 → 4.35 ms |
| `frame/edit` (rebuild) | 95 → 94 µs | 715 → 683 µs | 11.2 → 11.1 ms |

Rebuild frames gain little: they still flatten the new tree once, and their
cost is dominated by `view`, layout and paint.

On the Pixel 10a (`scripts/android-bench.sh cpu`, A/B against the previous
commit): `frame/scroll` 765 → 631 µs at 100 cards and 10.2 → 8.4 ms at
1000; `frame/edit` unchanged.

## Pointer targets

Dispatch doesn't walk the whole tree. `flat_ids` also caches each node's
`end`, its rank in paint order and the layer indices. A pointer event goes
to the nodes whose box (within their clip) holds it, the nodes the previous
event hit (so they see the pointer leave), the nodes hit at the press in
progress (so drags that leave keep tracking), and every layer (overlays
dismiss on taps anywhere). Those are sorted topmost first, and `walk_to`
descends only into subtrees that hold one, using `end` to skip the rest.

Tracked nodes are kept as (index, id); after a rebuild that moved one, it is
found again by id. Finding the hit nodes still scans every placed box, which
is all that's left of the cost: `frame/pointer_move` at 1000 cards went
282 → 4.3 µs (10 cards 2.5 µs → 172 ns).

## Not done

- Painting walks only subtrees that can show: `subtree_bounds` joins each
  node's box with its descendants' (layers aside), and `walk_some` leaves
  out those outside their clip that hold no layer. Placement visits every
  node, but over flat arrays: each node's `Kind` (layer, clips, inert,
  scrolls) is kept beside `ids`, and only widgets that `scrolls` are
  reached through the tree. The layout after a rebuild reads widgets only
  in the rebuilt ranges and the leaves taffy measures again, but still
  copies every node's box.
