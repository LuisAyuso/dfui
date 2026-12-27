# Performance

What a dfui frame costs, how that's measured, how dfui keeps it cheap, and
how to keep an app fast. The numbers are the latest measurements only. Open items live in `TODO.md` under
*Performance* and *Findings from gui-bench*.

## How a frame is spent

A state change rebuilds the subtree that owns it, lays out what was rebuilt,
paints, diffs the paint against the last frame and redraws only the damaged
area. An event that doesn't change state (hover, a scroll offset, an
animation tick) skips the rebuild and the layout. So an app's cost is mostly
decided by how much it rebuilds and how much of the screen changes.

## Measuring

Three layers, from cheapest to closest to a real app:

| Layer | Answers | Run |
| --- | --- | --- |
| dfui's own benches (below) | Did this commit make a frame cheaper or dearer? | `cargo bench --bench cpu` / `gpu`, `scripts/android-bench.sh` |
| [uibench](https://github.com/LuisAyuso/uibench) | What does one app cost in dfui against egui, iced, Rune and Slint: code, agent tokens, CPU? | `./measure.sh` there (headless sway) |
| [gui-bench](https://github.com/zortax/gui-bench), with dfui in [a fork](https://github.com/LuisAyuso/gui-bench) | How fast does dfui answer input as an app grows, against a dozen Rust GUIs? | `just` there (headless compositor) |

Run the first on every performance change; rerun the other two before and
after a performance release, and record the numbers here.

| What | How |
| --- | --- |
| CPU per frame | `cargo bench --bench cpu` (criterion, on `dfui::Bench`) |
| GPU per frame | `cargo bench --bench gpu` (GPU timestamps, on `GpuBench`) |
| The same on a phone | `scripts/android-bench.sh cpu` or `gpu` |
| An app, live | `RUST_LOG=dfui=info` logs `fps … cpu … gpu …` every 2 s |
| What is redrawn | `DFUI_SHOW_DAMAGE=1` tints each frame's redrawn area |
| What a pixel costs | `DFUI_SHOW_COST=1`: red is glyph curves tested, green instances drawn |
| An app's own screens | `dfui::Bench::new(app, viewport)`: `frame`, `update`, `paint`, `resize`, `event`, then `gpu(scale)` |
| Against other frameworks | uibench and gui-bench, above |

Compare builds back to back on the same machine: phone GPU clocks drift
between sessions, and desktop runs vary by up to ~10%. Phone numbers come
from `scripts/android-bench.sh` and need a connected device.

## dfui's own benches

Measured on 20 Dec 2026 at `d781975`, release builds. Desktop: Ryzen 5 3600
with an RTX 4060 Ti, CPU governor on performance. Phone: Pixel 10a
(Tensor G4, Mali-G715).

CPU per frame, without the GPU's work (400×800 logical px):

| Bench | 10 cards | 100 cards | 1000 cards | Phone, 100 / 1000 |
|---|---|---|---|---|
| Full frame (`frame/cards`) | 39 µs | 234 µs | 2.54 ms | 275 µs / 4.82 ms |
| One label changes (`frame/edit`) | 61 µs | 280 µs | 3.24 ms | 317 µs / 5.38 ms |
| Scroll (`frame/scroll`) | 26 µs | 38 µs | 165 µs | 40 µs / 423 µs |
| Hide nearly all, then show all (`frame/filter`) | | 147 µs | 1.39 ms | 159 µs / 2.56 ms |
| Reverse the order (`frame/sort`) | | 271 µs | 3.22 ms | — |
| Resize (`frame/resize`) | 67 µs | 436 µs | 4.33 ms | 406 µs / 4.69 ms |
| Pointer move (`frame/pointer_move`) | 0.16 µs | 0.72 µs | 6.8 µs | 0.86 / 6.5 µs |

Lists and tables:

| Bench | 1000 rows | 100 000 rows | Phone, 1000 / 100 000 |
|---|---|---|---|
| `list/frame` | 71 µs | 485 µs | 80 / 682 µs |
| `list/scroll` | 37 µs | 70 µs | 39 / 88 µs |
| `table/frame` | 109 µs | 613 µs | 122 µs / 1.03 ms |
| `table/frame_sorted` | 120 µs | 1.36 ms | 129 µs / 1.71 ms |
| `table/scroll` | 55 µs | 99 µs | 57 / 124 µs |

A keystroke in a text field (`typing/cards`) costs 8.6 µs alone and 73 µs
beside 100 cards (phone 10 / 67 µs). Text: laying out a paragraph 2.5 µs,
60 ns cached; a changed word 1.8 µs (phone 2.8 µs, 50 ns, 2.2 µs).

GPU per frame (1080×2400, scale 2.625), including the present pass from the
half-float canvas:

| Bench | RTX 4060 Ti | Mali-G715 |
|---|---|---|
| 10 cards (`gpu/cards_10`) | 160 µs | 2.44 ms |
| Screen of text (`gpu/text_wall`) | 135 µs | 3.69 ms |
| Same, redrawing the FPS meter area (`gpu/text_wall_partial`) | 38 µs | 239 µs |

The present pass is ~25 µs of those on the desktop and ~190 µs on the Mali;
a partial frame is ~15× cheaper than a full one on the phone. The phone holds
120 fps with every frame forced to a full redraw, against an 8.3 ms budget.

Boot: runtime and first layout without a window (`startup/cards_10`) 504 µs
desktop, 450 µs phone.

### A laptop with an integrated GPU

Surface Pro, i5-7300U with an Intel HD 620 (Mesa 26.3.3), measured on 27 Dec
2026 at `d4fb54e`. **This machine scales its clocks and throttles**: it has
no fan, and ran on the charger with the `powersave` governor and the
`balanced` profile. Read the numbers as what such a laptop gives, not as
a baseline to compare commits with, nor like for like with the desktop,
which ran on `performance`.

GPU per frame, same scenes and size as above, over two runs that agree
within 4%:

| Bench | HD 620 | GPU clock (of 1100 MHz) |
|---|---|---|
| `gpu/cards_10` | 4.5 ms | ~1000 MHz |
| `gpu/text_wall` | 4.8 ms | ~1000 MHz |
| `gpu/covers` | 3.9 ms | ~900–1000 MHz |
| `gpu/covers_cover` | 3.9 ms | ~800–900 MHz |
| `gpu/text_wall_partial` | 2.2 ms | ~300–430 MHz |

Text along a line (`gpu/slanted_*`), 20 lines of 12 letters at 30 px, over two
runs:

| Text | HD 620 |
|---|---|
| Upright, `PaintCx::text` | 4.7 ms |
| `PaintCx::text_along`, at 20° / 45° | 4.8 / 4.7 ms |
| `PaintCx::text_along`, on a wave | 4.7 ms |
| Outlines turned on the CPU, one `Shape` a line, at 20° / 45° | 26 / 32 ms |

About 2.1 ms of each is the present pass. One shape for many letters is dear
because its box is mostly empty and its bands hold the curves of many letters:
keep letters apart.

The clock drops when there is little to draw, so the partial frame looks
dearer than it is: don't divide it by the full one. Full frames fit a 60 Hz
budget (16.7 ms) three times over.

CPU per frame:

| Bench | 10 cards | 100 cards | 1000 cards |
|---|---|---|---|
| `frame/cards` | 62 µs | 388 µs | 7.06 ms |
| `frame/edit` | 95 µs | 519 µs | 7.81 ms |
| `frame/scroll` | 42 µs | 65 µs | 303 µs |
| `frame/filter` | | 238 µs | 4.12 ms |
| `frame/sort` | | 450 µs | 8.05 ms |
| `frame/resize` | 96 µs | 584 µs | 7.49 ms |
| `frame/pointer_move` | 0.24 µs | 1.1 µs | 9.6 µs |

| Bench | 1000 rows | 100 000 rows |
|---|---|---|
| `list/frame` | 108 µs | 724 µs |
| `list/scroll` | 61 µs | 113 µs |
| `table/frame` | 179 µs | 917 µs |
| `table/frame_sorted` | 190 µs | 2.06 ms |
| `table/scroll` | 91 µs | 159 µs |

A keystroke costs 15 µs alone and 115 µs beside 100 cards; a paragraph
4.8 µs, 74 ns cached; a changed word 2.8 µs; `startup/cards_10` 745 µs.

## uibench

[uibench](https://github.com/LuisAyuso/uibench) has one coding agent per
framework write the same app, a live list of 10,000 hosts, then measures the
app and what it cost to write.

Runtime, measured on 21 Dec 2026 with dfui 0.4.2, medians of three runs in a
headless compositor at 60 Hz, on the desktop above with the CPU governor on
performance. Live CPU is CPU time per second while the data updates (1000 ms/s
= one core busy); lines and binary are the app's:

| framework | live CPU | live fps | first frame | peak memory | lines | binary |
|---|---|---|---|---|---|---|
| dfui | 27 ms/s | 59 | 126 ms | 211 MB | 607 | 11.6 MB |
| egui | 38 ms/s | 60 | 182 ms | 342 MB | 569 | 20.0 MB |
| Rune | 48 ms/s | 60 | 25 ms (CPU-drawn, GPU at 213 ms) | 216 MB | 504 | 48.6 MB |
| Slint | 59 ms/s | 59 | 123 ms | 281 MB | 447 | 23.0 MB |
| iced | 997 ms/s | 27 | 210 ms | 462 MB | 557 | 15.5 MB |

The dfui row is the 1st run's app; the other two use 26–27 ms/s.

What building the app cost the agent, cheapest first:

| framework | tokens | vs cheapest | time to build | tool calls | KB read |
|---|---|---|---|---|---|
| Slint | 96,164 | 1.00× | 10m 27s | 36 | 25 |
| egui | 104,636 | 1.09× | 12m 40s | 36 | 32 |
| dfui (3rd run, after the app guide) | 113,203 | 1.18× | 4m 44s | 25 | 97 |
| iced | 115,734 | 1.20× | 7m 44s | 33 | 74 |
| dfui (2nd run, after the app guide) | 120,625 | 1.25× | 5m 32s | 33 | 104 |
| dfui (1st run) | 159,535 | 1.66× | 7m 49s | 40 | 175 |
| Rune | 253,184 | 2.63× | 10m 12s | 42 | 368 |

One attempt per row. The time is the agent's whole run, compiles and bench
runs included. Slint, egui, iced and dfui's 1st run shared the machine, dfui's
2nd and 3rd shared it with each other, and Rune ran alone, so tokens compare
better than times. The 1st dfui run is the like-for-like one: the later two had
the app guide (`docs/apps.md`) and widgets the first one lacked.

## gui-bench

[gui-bench](https://github.com/zortax/gui-bench) drives the same dashboard
(228 + 11 × rows elements) in a dozen Rust GUI frameworks under a headless
compositor at 144 Hz, and times each interaction from input to the frame
that shows it.

Typical response (the median of ten interactions: hovers, clicks, keys,
page switches, each from input to the frame on screen) in ms. dfui was
measured on 20 Dec 2026 at `d781975`, the other frameworks on 17 Dec 2026,
both with the CPU governor on performance;
"over" means the framework passed the 1-second budget at that size or a
smaller one:

| Framework | 30 rows | 300 | 1000 | 3000 |
| --- | --- | --- | --- | --- |
| dfui | 6.2 | 7.3 | 11.1 | 22.7 |
| zgui | 6.8 | 9.0 | 13.2 | 28.4 |
| iced (tuned) | 6.2 | 10.5 | 20.1 | 54.9 |
| egui | 6.5 | 11.5 | 21.0 | 50.3 |
| freya | 6.2 | 11.2 | 22.4 | over |
| tauri | 17.9 | 23.9 | 28.8 | 46.4 |
| dioxus | 15.4 | 18.2 | 25.8 | 64.2 |
| gpui-kit (tuned) | 8.5 | 26.8 | 77.6 | 217.1 |
| floem | 14.6 | 79.8 | over | over |
| vizia | 27.9 | 204.5 | over | over |

At 3000 rows dfui holds 135 fps on the live dashboard and 142 fps in a
fling, and idles at 0.7 ms of CPU a second (0.4 at 1000 rows), the least
of the twelve. Where it trails: interactions
that rebuild or reorder every row, at 3000 rows sort 61 ms, filter 51 ms,
search 33 ms and a page switch 63 ms; and resize, which lays out every node
again (37 fps at 1000 rows, 12 at 3000).

## How frames are kept cheap

Rebuild and state:

- A `stateful` or `Store` change rebuilds only its owner's subtree, not the
  whole view, and the flattened node list is spliced, not rebuilt
  (`docs/tree.md`).
- Lists reuse their key index while keys are unchanged and diff only
  on-screen rows; a sorted `table` keeps its last order and re-sorts it.
- Ids and cache keys hash with a multiply-xor hasher, not SipHash.

Layout:

- Only the rebuilt ranges of the tree are laid out again, and a resize is
  laid out once per loop pass at the last size.
- Rows and pages that leave the tree keep their layout nodes for a while,
  so a search or a page switch that brings them back doesn't measure them
  again.
- Widgets are reached through parent links, rounding happens in dfui's copy
  of the boxes, and taffy is built with only flexbox and block.

Text:

- Text layouts are cached per (text, size, width) and evicted after an
  unused frame; shaped words are cached at size 1, so changed text shapes
  only its new words. Words over 64 bytes skip the cache.

Paint and GPU:

- Only the damaged area is redrawn, and off-screen or clipped-out subtrees
  aren't painted.
- Only changed outline spans are uploaded; draw and present go in one
  submit per frame.
- Shadows draw as a ring around the opaque shape on top of them.

Input:

- Pointer events visit only the nodes under the pointer, the ones it left
  or pressed, and layers.
- Wheel, pointer and finger moves are batched and dispatched once per loop
  pass.

Memory:

- wgpu is asked for `MemoryHints::MemoryUsage`, and the desktop tries the
  primary backends before GL, so Mesa's GL and LLVM aren't loaded for
  nothing.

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
- **Sorted tables cost about twice an unsorted one.** A header sort
  (`Column::sort_by`) re-sorts the table's last order on every rebuild,
  one pass over the model while the order holds. For huge, often-updated
  tables keep the model in the order you want instead.
- **Keep text stable.** Unchanged text is a cache hit; text that changes
  every frame (a timer to the millisecond) reshapes every frame. Round what
  you show.
- **Animate small areas.** Only damaged pixels are redrawn, so a spinner
  costs its own box, but a pulsing full-screen background redraws the screen
  each frame. Stop animations nobody can see.
- **Check with the tools above**: `DFUI_SHOW_DAMAGE` for what redraws,
  `RUST_LOG=dfui=info` for frame times, `dfui::Bench` to time a screen in a
  test, and always a release build.
