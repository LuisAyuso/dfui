# Performance

What a dfui frame costs, how that's measured, what has been done to make it
cheaper, and how to keep an app fast. Open items live in `TODO.md` under
*Performance* and *Findings from gui-bench*.

## How a frame is spent

A state change rebuilds the subtree that owns it, lays out what was rebuilt,
paints, diffs the paint against the last frame and redraws only the damaged
area. An event that doesn't change state (hover, a scroll offset, an
animation tick) skips the rebuild and the layout. So an app's cost is mostly
decided by how much it rebuilds and how much of the screen changes.

## Measuring

| What | How |
| --- | --- |
| CPU per frame | `cargo bench --bench cpu` (criterion, on `dfui::Bench`) |
| GPU per frame | `cargo bench --bench gpu` (GPU timestamps, on `GpuBench`) |
| The same on a phone | `scripts/android-bench.sh cpu` or `gpu` |
| An app, live | `RUST_LOG=dfui=info` logs `fps … cpu … gpu …` every 2 s |
| What is redrawn | `DFUI_SHOW_DAMAGE=1` tints each frame's redrawn area |
| What a pixel costs | `DFUI_SHOW_COST=1`: red is glyph curves tested, green instances drawn |
| An app's own screens | `dfui::Bench::new(app, viewport)`: `frame`, `update`, `paint`, `resize`, `event`, then `gpu(scale)` |
| Against other frameworks | [gui-bench](https://github.com/zortax/gui-bench), below |

Compare builds back to back on the same machine: phone GPU clocks drift
between sessions, and desktop runs vary by up to ~10%.

## dfui's own benches

Desktop is a Ryzen 5 3600 with an RTX 4060 Ti; the phone a Pixel 10a
(Mali-G715). Release builds, measured at `8f187ba` unless noted; the December work below
came after, so these are due for a rerun.

CPU per frame, without the GPU's work (400×800 logical px):

| Bench | Desktop, 100 cards | Phone, 100 cards | Desktop, 1000 cards | Phone, 1000 cards |
|---|---|---|---|---|
| Full frame (`frame/cards`) | 503 µs | 582 µs | 8.77 ms | 11.6 ms |
| One label changes (`frame/edit`) | 562 µs | 643 µs | 9.78 ms | 12.6 ms |
| Scroll (`frame/scroll`) | 131 µs | 133 µs | 1.29 ms | 1.71 ms |
| Pointer move (`frame/pointer_move`) | 0.64 µs | 0.87 µs | 4.8 µs | 6.4 µs |

Lists and tables at 100 000 rows (desktop): `list/frame` 0.55 ms,
`list/scroll` 120 µs, `table/frame` 0.72 ms, 2.7 ms sorted.

GPU per frame, render pass only (1080×2400, scale 2.625):

| Bench | RTX 4060 Ti | Mali-G715 |
|---|---|---|
| 10 cards (`gpu/cards_10`) | 133 µs | ~2.3 ms |
| Screen of text (`gpu/text_wall`) | 113 µs | ~3.7 ms |
| Same, redrawing the FPS meter area (`gpu/text_wall_partial`) | 10.9 µs | 237 µs |

The phone figures include the present pass from the half-float canvas
(~190 µs on the Mali); a partial frame is ~15× cheaper than a full one there.

The phone holds 120 fps with every frame forced to a full redraw: ~3.2 ms GPU
and ~1.8 ms CPU on the bench screen, against an 8.3 ms budget.

Boot: runtime and first layout without a window (`startup/cards_10`) 644 µs
desktop, 578 µs phone; the demo's cold start on the phone 112 ms (median of
10, `adb shell am start -W`, which may end before dfui's first frame).

## gui-bench

[gui-bench](https://github.com/zortax/gui-bench) drives the same dashboard
(228 + 11 × rows elements) in a dozen Rust GUI frameworks under a headless
compositor at 144 Hz, and times each interaction from input to the frame
that shows it.

*To be filled in from the 17 Dec run: dfui against the other frameworks at
30, 300, 1000 and 3000 rows.*

The tuning in December (the list below), on dfui's app, against the 13 Dec
run:

| | Before | After |
| --- | --- | --- |
| Typical response, 3000 rows | 71.6 ms | 39.6 ms |
| Typical response, 1000 rows | 25.1 ms | 15.2 ms |
| Fling scroll | 54 fps | 141 fps |
| Live dashboard, 3000 rows: frame interval p99 | 20.8 ms | 6.9 ms |
| Menu open | 17.3 ms | 12.3 ms |
| Typing | 13.3 ms | 8.9 ms |
| One live tick, headless | 9.9 ms | 4.3 ms |

## What has been optimized

Rebuild and state:

- A `stateful` or `Store` change rebuilds only its owner's subtree, not the
  whole view (`90a6f0d`). Live tick at 1000 rows 24 → 7.2 ms.
- The flattened node list is kept between rebuilds and spliced, so other
  passes don't re-walk the tree (`docs/tree.md`).
- Lists reuse their key index while keys are unchanged, and diff only
  on-screen rows: `list/frame` 8.25 → 0.55 ms at 100 000 rows.
- Node ids, text keys, measure keys and shape keys hash with a multiply-xor
  hasher instead of SipHash (`0abb6ed`, `4f4c28e`): cached text layout
  100 → 61 ns, 1000-card frames −15%.

Layout:

- Only the rebuilt ranges of the tree are laid out again (`746c12f`).
- Resizes are laid out once per loop pass at the last size, not per event
  (`8794249`).
- Rounding happens in dfui's copy of the boxes, not in a taffy pass over the
  tree (`e2b110f`); taffy is built with only flexbox and block (`02af92b`).
- Placement reads flat per-node kinds instead of asking each widget
  (`c1fa602`).

Text:

- Text layouts are cached per (text, size, width) and evicted after an
  unused frame: frame CPU −82%.
- Shaped words are cached at size 1, so changed text shapes only new words:
  changing a label 7.9 → 2.2 µs.

Paint and GPU:

- Only the damaged area is redrawn; a partial frame is ~44× cheaper than a
  full one on the Mali before the present pass.
- Off-screen subtrees are skipped when painting (`507e516`), and nodes
  outside their clip aren't painted: 1000-card edit 12.1 → 8.5 ms, scroll
  4.6 → 1.2 ms.
- Only changed outline spans are uploaded.
- Shadows draw as a ring around the opaque shape on top of them:
  `gpu/cards_10` 156 → 133 µs.
- Draw and present go in one submit per frame.

Input:

- Pointer events visit only the nodes under the pointer, the ones it left or
  pressed, and layers: pointer move at 1000 cards 282 → 4.3 µs.
- Wheel, pointer and finger moves are batched and dispatched once per loop
  pass (`b684578`, `915e879`).

Memory:

- wgpu is asked for `MemoryHints::MemoryUsage`: VRAM 216 → 68 MB on the
  dashboard (`b9144eb`).
- Desktop tries the primary backends before GL, so Mesa's GL and LLVM
  aren't loaded for nothing: −130 MB RSS (`3bbb121`).

## Writing a fast app

Rebuilds are the cost an app controls; the rest dfui keeps cheap.

- **Keep state close to what it changes.** A change rebuilds its owner's
  subtree, so a menu's open flag, a hover or a selection belongs in its own
  small `stateful`, not in the page's. A ticking value (a clock, a live
  figure) belongs in a `store.view` around just the labels that show it.
- **Read changing data inside its owner's closure**, not from a clone
  captured elsewhere, or the change won't reach the view, and make each
  `Store` once, outside `view`.
- **Don't fear bursts.** Many `Store::update`s in one frame cost one rebuild.
- **Use `list`, `table` or `tree_view` for long collections**, never a
  `column` of every row: they build only the rows on screen. Give items
  `Keyed` keys that stay the same while the item lives, so rows keep their
  state and aren't rebuilt.
- **Sort big tables yourself.** Once a header sort (`Column::sort_by`) is
  on, `table` sorts the whole model again on every rebuild: 0.72 → 2.7 ms at
  100 000 rows. For large, often-updated tables keep the model in the order
  you want and sort only when the data or the order changes.
- **Keep text stable.** Unchanged text is a cache hit; text that changes
  every frame (a timer to the millisecond) reshapes every frame. Round what
  you show.
- **Animate small areas.** Only damaged pixels are redrawn, so a spinner
  costs its own box, but a pulsing full-screen background redraws the screen
  each frame. Stop animations nobody can see.
- **Check with the tools above**: `DFUI_SHOW_DAMAGE` for what redraws,
  `RUST_LOG=dfui=info` for frame times, `dfui::Bench` to time a screen in a
  test, and always a release build.
