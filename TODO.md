# dfui roadmap

Open work by topic. Done items live in the git log; the few kept at the end
record a measurement or a rejected idea, so nobody redoes them. Findings from
apps are written as "an app": don't name private apps here.

Current performance numbers are in `docs/performance.md`.

## Release plan

0.4.0 (bug fixes), 0.4.1 (additive API), 0.4.2 (performance) and 0.5.0
(theme, Android in `dfui-android-glue`, input methods and the edit menu)
are released. Every change notes a breaking one in `CHANGELOG.md` as it
lands.

## Next API work

Each hit by an app and decided on 2026-12-22; keep each additive.

- [ ] Drag on a `number_input` to change it, like egui's `DragValue`,
      once an app asks.
- [ ] Async follow-ups: task modifier on `stateful` (results into its own
      state), async event handlers (`cx.spawn`), sync provider reads in
      `stateful` builds, Suspense-style boundaries.
- [ ] `App::resumed` on Wayland and Windows: winit 0.30 sends no `Occluded`
      there (Wayland has the `suspended` toplevel state).

## Widgets

- [ ] Data model follow-ups: selection by key, filter adapters, lazy tree
      children, paged remote data, horizontal virtualization for wide tables.
- [ ] A card stack (fold/unfold, kinetic scroll, shadows on the card above)
      is copied in two apps: a dfui widget with a card-painting callback.

## Composer (experiment, `tools/composer`)

- [x] Layers of shapes with nodes to drag, add, remove and bend, components
      dropped from a palette, and export to a Rust module.
- [ ] Layouts that adapt: pin items to edges or stretch them. The export has
      one fixed size.
- [ ] Several items selected at once, groups, align and distribute.
- [x] Rounding all corners of a shape, or the selected ones.
- [x] Text along lines and shapes.
- [x] A reference image to draw over, with see-through components.
- [ ] Cut, copy and paste of items; between windows, `EventCx` would have to
      read the clipboard.
- [ ] Holes in shapes.
- [ ] Hand-drawn layouts under `Direction::Rtl`: components mirror, shapes
      don't.

## Layout

- [x] Scrollbars (`Scrollbar`): sliding in while used, always there or none.
- [x] Overscroll bounce at the ends of scrollers, by finger, fling and wheel.
- [ ] A scroller at its end keeps the wheel instead of passing it on to the page
      around it; only text fields pass it on.
- [ ] Drop the fresh-node workaround in `layout.rs` once a taffy release
      has the fix for DioxusLabs/taffy#1354 (PR #1425).

## Overlays and navigation

- [ ] Swipe from the edge to open a `drawer`, drag to close, the slide
      following the finger.
- [ ] Hero follow-ups: move an app's flying title onto `PaintCx::hero`
      (its glyph morph stays in the app); any element as a hero needs its
      painted instances scaled; no fade-out for an overlay that a picture
      leaves, as its content goes at once.

## Text

- [x] Text input: desktop IME composition through winit.
- [x] Android system clipboard, in `dfui-android-glue`.
- [x] Edit menu: long press or right click in a text field.
- [x] Text input: several lines (`.lines(2..=5)`), dots for paste while the
      clipboard is empty, and the caret where the input method puts it.
- [ ] Text input: keyboard-aware insets on Android and touch selection
      handles. A field of several lines is laid out whole on every paint. The edit
      menu doesn't animate; a pen on Linux is a mouse to winit 0.30, so it
      opens the menu with its side button only.
      Password fields only turn the IME off; `set_ime_purpose` is
      Wayland-only in winit 0.30.
- [x] Bidi (unicode-bidi): mixed-direction lines in visual order.
- [x] Caret, selection and hit-testing in right-to-left typed text (`src/caret.rs`).
- [ ] Fallback chains beyond the default font (emoji, CJK), system fonts.
- [x] Labels break words longer than a line.
- [ ] Line breaking by language: long words break at any letter, and Chinese,
      Japanese and Thai, which have no spaces, only at the line's end.
- [ ] Have native speakers check the demo's German, Spanish and Arabic.
- [x] Mirrored layouts for right-to-left languages: `provide(Direction::Rtl, ..)`.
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
      targets than pointer ones. The composer sizes each control down by
      hand; the slider's thumb and `dropdown` can't be.
- [ ] Follow the system's reduce-motion setting with `Theme::motion`
      (Android `ANIMATOR_DURATION_SCALE`, `prefers-reduced-motion` on web).
- [ ] Default line heights on the 4 px grid (`TextSizes` can hold them; the
      defaults keep the font's), and apps' own text on the scale (the demo
      still uses literal sizes).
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

- [x] `App::fullscreen_changed`, also when the window manager changes it.
- [ ] Build and try `dfui-android-glue` on a device: the multi-line keyboard
      type and the clipboard check were written without compiling them. Build
      the other crates in `libs/` against this release too.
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
- [ ] Android extras in `dfui-android-glue`? Android services
      aren't dfui's job, but several apps wrote the same JNI by hand:
      opening a URL (`ACTION_VIEW`), picking an image (`ACTION_GET_CONTENT`,
      needs app Java whose activity runs `System.loadLibrary` in a static
      initializer), location with its permission. `jni_str!`/`jni_sig!`
      expand to `::jni::…`, so `dfui_android_glue::jni` can't be used on its own.
- [ ] arm64 builds crash on x86_64 emulators when typing: the `EditorView`
      natives are registered by raw pointer and, under Berberis
      translation, ART calls the arm64 code as x86 (SIGSEGV in
      `commitText`). `docs/android.md` says to build x86_64 instead.
- [ ] Editor view: send the text and selection to the `InputConnection`
      (`getTextBeforeCursor` is empty, so predictions miss context);
      `deleteSurroundingText` ignores text after the caret; no
      `setComposingRegion` or `setSelection`; verify composing on a device.
- [ ] Memory: a bare spinner app peaks at 329 MB RSS on NVIDIA/Vulkan
      against Slint's 164 MB on GL; see how much is the driver.

## Web

- [ ] Each example is ~2.2 MB of wasm before `wasm-opt` (CI doesn't run it
      yet); the demo's job runner uses OS threads, so the demo isn't on the
      web; write the site's introduction and concepts pages. No IME and an
      in-page clipboard on the web, by choice: it isn't a target
      (`docs/web.md`).

## dfui-image

For a later release, with the other libs.

- [ ] Decoding stays out of core. A `dfui-image` crate in `libs/` could
      decode on a thread pool behind per-format features, show a
      placeholder and cache by key. Mipmaps need texture mip levels in core
      (apps downscale covers themselves; bitmaps drawn far below their size
      alias).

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

- [ ] List frames still O(n): reading every key to spot a change and the
      height prefix sum (~0.5 ms at 100 000). Needs a change version on
      `ListModel` and summed heights.
- [ ] A redraw with nothing rebuilt walks all nodes (7.5 ms at 33k), and
      per-row cost grows with size (13 → 23 → 27 µs at 300 → 1000 → 3000
      rows on gui-bench): skip subtrees outside the viewport.
- [ ] Layout still copies every node's box after a rebuild, and placement
      places every node (about 1.5 ms together at 33k); pointer moves still
      place every node (flat, about 1 ms at 33k).
- [ ] Resize: 11 ms CPU a frame at 1000 rows on gui-bench, taffy relaying
      out every node; labels that don't wrap could keep their size.
- [ ] Heap grows ~25 KB per row (11 nodes): 14 → 88 MB from 30 to 3000 rows.
- [ ] Reordering rows (a sort) costs a full rebuild: 15 ms at 1000 rows on
      gui-bench, `frame/sort`. Move kept rows instead of rebuilding them.

Current numbers are in `docs/performance.md`. Run variants alternately,
especially on the phone: it warms up, and a second run read up to +36%
slower.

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

- [x] Property tests for wrapping (`src/text.rs`), carets in several rows
      (`src/caret.rs`) and scrolling (`src/runtime/scrollbar_tests.rs`), next
      to the one for the tree (`src/runtime/stress.rs`).
- [ ] Property tests don't cover `table`, `tree`, sideways or nested scrolls,
      or an input method composing.
- [ ] Test hooks in production code: `ime_requests` on `Runtime` and the
      settable clock.
- [ ] Bless `edit_menu_labels`, `text_input_lines`, `scrollbars`,
      `long_words` and `scroll` (which now shows its scrollbar) again on the reference
      machine: they were made on a laptop, whose GPU draws a few pixels
      differently.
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

- [x] Benchmarked the node identity work (`e0b0702`) against `b36a3d6`,
      desktop, old/new/old: no change outside the noise. The old code alone
      moved up to +7.8% between runs (`frame/edit/1000` 3.20 → 3.45 ms,
      new 3.38); every other bench within ±3%.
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
- [x] `side_panel` and `drawer` keep their own slide instead of `offset`:
      how far they travel comes from the clip at placement, and a popup
      above its anchor flips it, which an offset set while building can't
      express.
- [x] dfui stays free of an SVG parser: `tools/svg2path` converts icons,
      strokes included, into assets `Shape::from_bytes` loads.
- [x] Rejected: a `dfui::data_dir()`. dfui is a UI library, not an app
      framework; where an app keeps its files is the app's business.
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
