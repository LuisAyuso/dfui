# dfui roadmap

Open work by topic. Done items live in the git log; the few kept at the end
record a measurement or a rejected idea, so nobody redoes them. Findings from
apps are written as "an app": don't name private apps here.

Baseline (Pixel 10a, Mali-G715, release build): bench screen of 64dp text at
60 fps, ~5.1 ms GPU / ~2.2 ms CPU per frame; normal demo screen ~4.5 ms GPU.
At 120 Hz (full redraws forced): bench ~3.2 ms GPU / ~1.8 ms CPU, demo
screen ~2.6 ms GPU; the GPU likely clocks higher at 120 Hz.

## Release plan

- **0.4.0** fixes bugs, and is the release where behavior may change.
  Android-specific issues wait (see *Android and platform*).
- **0.4.1** extends the API: new widgets, modifiers and options. Additive
  only: nothing that compiles on 0.4.0 changes behavior.
- **0.4.2** is performance, fully compatible, measured on all three
  benchmark layers before and after.

Every change notes a breaking one in `CHANGELOG.md` as it lands.

## 0.4.0: bug fixes

The node identity work (type in ids, typed and repeated keys, `OneOf`) is a
behavior change and makes `Element::key` generic, so it ships as 0.4.

- [x] Keep-alive pages: `offstage(hidden, child)` keeps a hidden child's
      state, tasks and scroll offsets without laying it out, painting it or
      giving it input, for tabs and a page over a list that keeps its scroll.
- [x] `list` with repeated keys in its model: each repeat gets its own key
      by its order among the repeats (heights, anchor, animations, state),
      and debug builds warn once; the stress test generates them.
- [x] `snapshot()` runs two seconds of a virtual clock first, so builders
      resolve and animations rest; `Bench` gives new tasks their first poll
      after each rebuild, as a window does.
- [x] A re-sorted `table` starts from the top: its rows are a new list per
      sort, instead of one that kept the first visible row in place.
- [x] Benchmarked the identity work and the fixes above (`e0b0702`) against
      `b36a3d6`, desktop, old/new/old: no change outside the noise. The old
      code alone moved up to +7.8% between runs (`frame/edit/1000`
      3.20 → 3.45 ms, new 3.38); every other bench within ±3%.
- [x] Release notes: under "Unreleased" in `CHANGELOG.md`.

- [x] A tapped button, icon, toggle, checkbox or radio claims the press and
      its release: they no longer reach widgets under it, only its ancestors
      (a `scroll` still drags). `block_pointer` covers taps between buttons.
- [x] A touch that had two fingers ends with `Cancel` unless a widget
      captured it, so two still fingers don't tap; maps keep panning.
- [x] `list` slides in a single new row; a batch arriving in one rebuild
      appears in place.
- [x] The focus ring takes its widget's theme accent, and the default
      accent is held to 3:1 on background, surface and track.
- [x] `Theme::from_colors(background, surface, ink, accent)` works out the
      other roles, so a dark theme no longer keeps light fills (a
      `Theme::dark()` preset is 0.4.1).
- [x] A fixed `.width()` holds and lets wider content overflow; its docs
      point to `min_width` for equal badges that grow with their label.
- [x] `Bench::settle` waits in real time for `blocking` work started on
      its thread.
- [x] Stress test: popup content and each shown dialog get oracle paths, so
      state inside overlays is checked too.
- [x] Taffy upstream: already reported as DioxusLabs/taffy#1354 (still in
      0.17.0), fix in PR #1425. Drop the fresh-node workaround in
      `layout.rs` once a taffy release has it.
- [ ] Release: bump to 0.4.0, date the changelog, tag, then move the apps
      to 0.4 and run the ones the changes touch.

## 0.4.1: API extensions

Additive API, each hit by an app.

- [x] `Theme::dark()`: a dark preset beside the default light theme.
- [x] `watch_all` and `Store::notifier` (was: `watch` takes one notifier): an app reused its render thread's for UI
      changes too, so each rendered page rebuilt the reader and each cover
      the whole grid. Several notifiers per `watch` would cover it.
- [x] `window_size()` (was: no viewport size in `view`): one page or two depends on portrait vs
      landscape, so an app learned it in `paint`, stored it in a cell and
      notified, costing a rebuild per rotation. A `layout_builder(|size| ..)`
      or the window size in `BuildCx`/`Scope`.
- [x] `Tap::gesture` and `EventCx::wake_at` (was: gestures in custom widgets): `Tap` is `pub(crate)` and there's no long
      press or double tap, and `PaintCx` can't update state, so a long press
      requests a redraw on down, checks the time in `paint`, and fires
      through an `Rc<RefCell>` plus a `Notifier`. A public `Tap` with long
      press and double tap, `EventCx::now`, and updates queued from `PaintCx`.
- [x] `Dropdown::width(w)` (was: takes no width and sizes to its label).
- [x] `icon(..).rotate(deg)`: wind direction was eight arrow icons, so only
      eight directions.
- [x] Documented on `icon_button` (was: `icon_button`'s 10 px padding makes grids of icons sparse, and an inert
      slot drawn with `icon` is a different size from the buttons beside it.
      Document the padding, or offer an inert `icon_button`.)
- [x] `.aspect(ratio)` (was: height-for-width leaves): a card whose height follows its width needed
      a custom `Widget::measure`; an aspect modifier would cover it.
- [x] `revealed(on, child)` in a `scroll` (not yet `list`) (was: scroll to a child): `start_at(fraction)` only approximates "show the
      current row"; `reveal` needs its span in content px.
- [x] `opacity(a, child)` (was: opacity of a subtree, animated or not): an article page "faded in" under
      a paper-colored cover; `pulse` fades only the container's own fill.

## 0.4.2: performance

Compatible only. Each item is measured on the local benches first, then on
gui-bench and uibench (see *Benchmarks*).

- [x] `table` re-sorts its last order, one pass while it holds: 2.6 → 1.4 ms
      sorted at 100 000, against 0.63 unsorted (was: sorts the whole model
      on every rebuild).
- [ ] List frames still O(n): reading every key to spot a change and the
      height prefix sum (~0.5 ms at 100 000). Needs a change version on
      `ListModel` and summed heights.
- [ ] A redraw with nothing rebuilt walks all nodes (7.5 ms at 33k), and
      per-row cost grows with size (13 → 23 → 27 µs at 300 → 1000 → 3000
      rows on gui-bench): skip subtrees outside the viewport.
- [ ] Layout still copies every node's box after a rebuild, and placement
      places every node (about 1.5 ms together at 33k); pointer moves still
      place every node (flat, about 1 ms at 33k).
- [ ] Resize at 1000 rows: 12 ms CPU a frame on gui-bench. `frame/resize`
      at 1000 cards went 7.5 → 4.3 ms once `walk_to` reached nodes by parent
      links instead of scanning siblings; the rest is taffy relaying out
      every node, and labels that don't wrap could keep their size.
- [x] Rows that leave and come back (a search, a page switch) were laid out
      from scratch, about ten measures per label: their taffy nodes are now
      kept detached, up to the largest tree's count. `frame/filter` at 1000
      12.4 → 1.4 ms.
- [ ] Heap grows ~25 KB per row (11 nodes): 14 → 88 MB from 30 to 3000 rows.
- [x] Word cache limits: words over 64 bytes skip the cache, and a test
      covers the clear when full.

## Later API candidates

Open 0.4.1 candidates, each hit by an app; pick by demand and keep each
additive.

- [ ] Async results into a model: an app drains an mpsc channel inside its
      `watch` build. A documented pattern (or a channel source that applies
      results to a `stateful`) for "spawn work, merge result into app state".
- [ ] Public headless test driver (needs design decisions; no new
      dependencies, so no PNG crate): `Bench` (`event`, `advance`, `shot`)
      reproduced real crashes by tapping through screens, but it is
      `#[doc(hidden)]`, has no system-bar insets (taps needed a −24 px
      offset against the device) and takes raw pointer events. A
      `tap(x, y)` with device-like insets, a way to save `Pixels` as PNG,
      and a clock widgets can read (a long-press test sleeps in real time).
- [ ] Images: fit modes (`image(..).fit(..)`: contain, cover, fit width or
      height each needed a custom widget), a placeholder, mipmaps (apps
      downscale covers themselves), a decode thread pool.
- [ ] Numeric input: `Keyboard::Number` shows digits but doesn't filter or
      cap length. `number_input` follow-ups: clamp on blur too (only Enter
      now), step with Up/Down or drag like egui's `DragValue`, decimals.
- [ ] `tabs`/`segmented`: label font and size are fixed; tab bars can't
      scroll when their labels don't fit (`segmented.rs`).
- [ ] List row: title, subtitle, trailing actions.
- [ ] Striped grid of plain rows: `table` needs a `Keyed` model; a
      `grid(rows)` with column widths and a highlighted row would do for
      computed rows like a payment schedule. Rows that line up only by a
      fixed `width` on every cell wrap a cell that's too narrow (unless
      `max_lines(1)`), and a shorter last cell shifts the row.
- [ ] `drawer` is modal, 280 px and left edge only.
- [ ] An animated offset/translate for a widget: a side panel slides by
      returning its offset from `Widget::scroll` and calling
      `request_placement`.
- [ ] Per-glyph outlines from `PaintCx`: its `Text` is private, so an app
      kept its own `Text::default()` in a thread local for `glyph_paths` and
      `line_height`, and couldn't get a font's ascent.
- [ ] Word positions of a wrapped layout: `TextLayout::glyphs` is private, so
      an app re-implemented the greedy wrap, measuring at 1000 px because
      `layout` rounds widths up to whole px.

## Benchmarks

Three layers, from cheapest to closest to a real app:

1. **Local** (`cargo bench --bench cpu` / `gpu`, `scripts/android-bench.sh`):
   dfui alone, per commit.
2. **uibench** ([LuisAyuso/uibench](https://github.com/LuisAyuso/uibench)):
   one app written by an agent per framework (dfui, egui, iced, Slint),
   compared on code, tokens and CPU.
3. **gui-bench** ([zortax/gui-bench](https://github.com/zortax/gui-bench)): a
   dozen Rust GUI frameworks driven by a headless compositor; dfui's app is
   in the fork [LuisAyuso/gui-bench](https://github.com/LuisAyuso/gui-bench).

- [x] The three layers are in `docs/performance.md` (*Measuring*).
- [x] uibench is public (MIT): the report is its README, the dfui apps build
      from crates.io 0.3.2, paths are relative.
- [x] gui-bench is forked with `apps/dfui` on dfui 0.3.2 (`main` and a `dfui`
      branch for an upstream PR). Upstream has no license file: ask before
      offering more than the fork.
- [ ] Move both to dfui 0.4 once it's released.
- [ ] Rerun both after 0.4.0 and again after 0.4.2; record the numbers in
      `docs/performance.md`.

# Backlog

Not planned for a release yet, by topic.

## State and identity

- [x] Hidden (`offstage`) and sliding-out subtrees get no input at all:
      keys, text and Back skip them as pointer events did, and focus leaves
      a node once it is hidden. The stress test hides and shows subtrees.
- [ ] Async follow-ups: task modifier on `stateful` (results into its own
      state), async event handlers (`cx.spawn`), sync provider reads in
      `stateful` builds, Suspense-style boundaries.
- [ ] Foreground events: an app left in the background and reopened is
      never told, so a "refresh after 6 h" check ran on a thread every
      15 min. An `App::resumed` (or a `Notifier` for it).
- [ ] A dashboard that keeps all its UI state in one root `stateful`
      rebuilds the page for a menu toggle; worth a line in `docs/apps.md`
      on small `stateful`s for local flags.

## Widgets

- [ ] Data model follow-ups: selection by key, filter adapters, lazy tree
      children, paged remote data, horizontal virtualization for wide tables.
- [ ] A card stack (fold/unfold, kinetic scroll, shadows on the card above)
      is copied in two apps: a dfui widget with a card-painting callback.

## Layout

- [ ] Horizontal scroll; overscroll bounce/glow.

## Overlays and navigation

- [ ] A shared-element (hero) transition: an app drew the flying title in a
      `Layer::Parent` widget over the page while the in-flow slot stayed
      empty, shared the slot's rect through an `Rc<Cell<_>>`, and asked one
      frame past landing so the slot paints in place. Words that change
      line between the two layouts need care.

## Text

- [ ] Text input: desktop IME composition, multi-line, keyboard-aware insets
      on Android, Android system clipboard and touch selection handles.
- [ ] `Label::emphasized` morphs only the bundled DejaVu; other regular/bold
      pairs switch font halfway (an app morphed Noto Serif itself with `Morph`).
- [ ] Bidi (unicode-bidi): mixed-direction lines come out in logical order.
- [ ] Fallback chains beyond the default font (emoji, CJK), system fonts.
- [ ] Line breaking beyond spaces (long words/URLs).
- [ ] Adaptive cubic→quadratic split for CFF fonts (fixed 4-way split today).
- [ ] Test with variable fonts / overlapping contours.
- [ ] True signed distance (cubic solve) if text outlines/glow/blurred
      shadows are needed; the shader computes coverage only.

## Input and gestures

- [ ] Multi-touch rotation.

## Animation and paint

- [ ] Layout animations (size/position): need a rebuild or relayout per
      frame while running. List rows animate without one (FLIP offsets).
- [ ] Morph any glyph into any other: corner counts differ, so pairs fall
      back to index pairing; a curve-matching pass (Sederberg & Greenwood
      1992, dynamic programming) would replace it.
- [ ] Move the hybrid morph from `demo/examples/glyph_lab.rs` into
      `anim::Morph`: dense DP with corners pinned, cutting the exact curves.
      It tears about half as often and keeps corners. Skeleton strokes are
      the candidate for topology changes and a pen animation.
- [ ] Tune the pen route in `glyph_lab` (`plan`): E, G, J, Q, g, 9 start away
      from where a hand would.
- [ ] Morphs across topology changes (O → C): an unpaired hole shrinks to its
      centre but can leave the outer contour on the way, showing as fill.

## Theming and design rules

From `docs/design-rules.md`, measured with `cargo test -p dfui audit --
--nocapture` against Material, Fluent, Apple's HIG and WCAG 2.2.

- [ ] No control but `icon_button` reaches 44 (HIG) and none reaches
      Material's 48. A density setting would give touch platforms larger
      targets than pointer ones.
- [ ] Follow the system's reduce-motion setting, scaling `tokens::motion`
      (Android `ANIMATOR_DURATION_SCALE`, `prefers-reduced-motion` on web).
- [ ] Line heights per text size in `tokens::text`, and apps' own text on the
      scale (the demo still uses literal sizes).
- [ ] The audit asserts target size, control height, tokens and
      containment; contrast and type rules join it as they are fixed.

## Color schemes

- [ ] Decide whether `wheel.rs` (the `color_wheel` demo) becomes a crate in
      `libs/` or part of core. It needs only `Color` and `Theme` so far.
- [ ] `Theme` has one accent: the second to fourth curves reach widgets only
      through `.accent(..)` and `.bg(..)` by hand.
- [ ] The wheel's surface holds only saturated colors, so light fills of
      green or yellow are neon; curves need a depth towards gray.

## Android and platform

- [ ] A writable app directory: two apps took
      `AndroidApp::internal_data_path` and an XDG fallback or the working
      directory on the desktop by hand. A `dfui::data_dir()`.
- [ ] Android app scaffold: each app copies the `cdylib` crate type,
      `android_main` with `android_logger`, the INTERNET permission and the
      icon resources, and has to know cargo-apk needs `--lib` next to a
      desktop `main.rs`. An `android_main!(App)` macro and a template.
- [ ] Release template: two apps share a workflow (tag → tests → signed
      `cargo apk build --release` → GitHub release, keystore from secrets,
      `CARGO_APK_RELEASE_KEYSTORE`). Document it or ship it as a template.
- [ ] Packaging beyond cargo-apk: services and app Java classes can't be
      declared, so an app builds its APK by hand (javac, d8, aapt2,
      zipalign, apksigner). cargo-apk is also deprecated and capped at NDK
      platform 35; evaluate xbuild or cargo-ndk + Gradle.
- [ ] Image picking needs app Java: an activity method that starts
      `ACTION_GET_CONTENT`, copies the result to app storage and calls a
      native method, which only resolves if the activity runs
      `System.loadLibrary` in a static initializer. Offer
      `dfui::android::pick_image` or document the pattern.
- [ ] Location and permissions: an app asks for the permission and keeps
      the providers updating through a `PendingIntent` nobody receives,
      reading the newest fix once a second. A `dfui::android` helper.
- [ ] `jni_str!`/`jni_sig!` expand to `::jni::…`, so `dfui::android::jni`
      can't be used on its own. An `android::open_url` helper for the
      common case (an `ACTION_VIEW` intent).
- [ ] arm64 builds crash on x86_64 emulators when typing: the `EditorView`
      natives are registered by raw pointer and, under Berberis
      translation, ART calls the arm64 code as x86 (SIGSEGV in
      `commitText`). Investigate; at least tell apps in the README's Android
      section to build `x86_64-linux-android` for the emulator.
- [ ] Editor view: send the text and selection to the `InputConnection`
      (`getTextBeforeCursor` is empty, so predictions miss context);
      `deleteSurroundingText` ignores text after the caret; no
      `setComposingRegion` or `setSelection`; verify composing on a device.
- [ ] Memory: a bare spinner app peaks at 329 MB RSS on NVIDIA/Vulkan
      against Slint's 164 MB on GL; see how much is the driver.

## Web

- [ ] Each example is ~2.2 MB of wasm before `wasm-opt` (CI doesn't run it
      yet); the demo's job runner uses OS threads, so the demo isn't on the
      web; system clipboard and IME on the web; write the site's
      introduction and concepts pages.

## dfui-plot

- [ ] Stable colors per group: grouped layers color by rank among the groups
      present, so a missing group shifts the rest.
- [ ] Hover crosshair and tooltip, pan and zoom with a reset (double click).
- [ ] Linked x axes between plots, for a tall chart over a short one.
- [ ] Facets, per-layer data, area and stacked bars, log scales.
- [ ] Bucketed stats next to raw x: a `Stat::Mean` over hourly buckets beside
      exact times needs the app to centre the buckets; `Layer::bin(width)`.
- [ ] Lines past a few thousand points: decimate harder (2 points per px
      column), or cache them as `Shape`s while the data is unchanged.
- [ ] Cache stats between paints when the data is unchanged; only matters
      past ~100k rows.

## dfui-map

- [ ] Next: golden tests, labels stored as text, fling after a pan.
- [ ] Scales for regions and countries: levels and tile sizes are fixed in
      metres for a city, so a country only draws in km units (see
      `libs/map/README.md`, Limitations). Derive them from the extent, or
      take the unit in `MapBuilder`.
- [ ] Map markers: two apps paint markers on an overlay and hit-test taps
      themselves (`dfui::Placer` picks which show). A marker layer (points
      with a priority, drawn and hit-tested by the map).

## dfui-bevy

- [ ] One overlay per window, skip unchanged frames, keep the overlay node
      out of Bevy picking.

## Performance

CPU baseline (`cargo bench`, desktop): one frame of rebuild + layout + paint
+ diff costs ~265 µs for 10 cards and scales linearly (~32 µs/card). Laying
out a 300-char paragraph: ~34 µs uncached (shaped), ~0.1 µs cached. Run
variants alternately, especially on the phone: it warms up, and a second run
read up to +36% slower.

- [ ] Low priority: `Layout::measure` re-checks unchanged nodes when an app
      rebuilds from the root, ~0.1 µs a node (0.9 of 3.1 ms at 1000 cards),
      mostly the id lookup and `Style` compare. Reuse the kept node by index
      when the ids line up.

GPU opportunities, from reading `shader.wgsl` (unmeasured; time each with
`GpuBench` and `scripts/android-bench.sh`, and use `DFUI_SHOW_COST`):

- [ ] Fewer varyings per vertex: `rect` → `vec2` and `color` → two
      `pack2x16float` words, 28 → 24 floats. Vertex-side work measured as
      noise; low value.
- [ ] Guard `cost += 1u` in `ray_coverage` with `if show_cost`. Likely a
      no-op: `show_cost` is an override constant.
- [ ] Shape anti-aliasing without derivatives: pass the scale in `Globals`
      instead of `length(dpdx(d), dpdy(d))`. Marginal.
- [ ] Glyph/path coverage has no shader-only win left; further gains need
      data changes (half-precision curves, more bands for large paths such
      as map tiles).

## Testing and tooling

- [ ] Test hooks in production code: `ime_requests` on `Runtime` and the
      settable clock.
- [ ] Goldens only run on the reference machine (a tolerance or a pinned
      software GPU would let CI run them); pattern tests use fixed
      coordinates. Fold the demo's `#[ignore]` snapshot tests into them.

## Docs and agents

- [ ] Agents read `docs/api.md` whole (54 KB, over half of what they read
      when writing an app). Split it: an app-facing file (app, widgets,
      state, theme, models, ~25 KB), one for custom widgets and internals
      (~17 KB) and the libs (~9 KB).
- [ ] 178 undocumented public items; `site/pages/concepts.md` is a stub.

## Code health

- [ ] Long functions: `Runtime::dispatch`, `Renderer::new`, `Renderer::draw`,
      `layout::measure`, `text_input::event`.
- [ ] List ghosts are recognized by `position == Absolute` (`Slot::inert`);
      use an explicit flag.
- [ ] Duplicated cubic-to-quadratic splitting in `outline.rs` and `svg2path`.

## Decisions and measurements

Kept so they aren't redone.

- [x] Node identity: an id hashes the parent, the widget type (and `OneOf`
      arm) and the key (hashed with its type) or slot; repeats get their
      own id. Same-type `if` branches still share state unless keyed or in
      a `OneOf`, as in React and Flutter (`docs/tree.md`, Identity).
- [x] State management: messages removed; `provide` injects values and
      services, `stateful` owns UI state, builders read async sources
      (`docs/state-management.md`, "Decision").
- [x] Text in a `row` shrinks and wraps by default, as in CSS flex: a short
      label beside a long name needs `.shrink(0.0)` and the long one
      `.max_lines(1)` (`text_in_a_short_row` golden).
- [x] dfui stays free of an SVG parser: `tools/svg2path` converts icons,
      strokes included, into assets `Shape::from_bytes` loads.
- [x] `Event`, `Key` and `Keyboard` are `#[non_exhaustive]`; `taffy` stays
      re-exported (`Widget` speaks its `Style`), so a `taffy` upgrade is a
      dfui breaking change.
- [x] taffy builds without grid, float, calc and content size: every
      rebuilt node clones and compares a `Style`, and grid's fields made that
      most of a sort at 3000 rows (71 → 51 ms). Layout rounds boxes in its
      own copy with taffy's rounding pass off (menu click at 3000 rows
      19.5 → 10 ms).
- [x] Node ids, text, measure and shape keys hash with `IdHasher`
      (multiply-xor) instead of SipHash, which was 12% of the CPU on live
      updates: cached text layout 100 → 61 ns, 1000-card frame and edit −15%.
- [x] Phone CPU benches, `8794249` against `f1da067` (before partial
      rebuilds): 1000 cards frame 10.6 → 5.4 ms, edit 11.5 → 6.3 ms, scroll
      1.15 → 0.42 ms; a keystroke above 100 cards 556 → 110 µs.
- [x] Rejected after measuring: curves inline in each band list, to drop one
      dependent load per curve. Text wall 113 → 109 µs on desktop, 3.41 ms
      unchanged on the Pixel 10a, for ASCII outlines growing 89 → 253 KB.
- [x] Rejected after measuring: 24 vertices per instance. Cutting holed
      shadows into strip instances (6 vertices each) made no difference
      outside the ±10% noise on the Pixel 10a; these screens are fragment-
      and bandwidth-bound.
- [x] Shadows as a ring around the opaque shape: `gpu/cards_10` 156 → 133 µs
      on desktop, no measurable change on the Pixel 10a.
- [x] The present pass (canvas → screen) costs ~30 µs a frame more than the
      old canvas copy on the Pixel 10a, and a half-float canvas costs the
      same as an 8-bit one. Draw and present share one submit: timing across
      two submits counted Android's idle gap between them.
