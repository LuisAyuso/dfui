# dfui roadmap

Baseline (Pixel 10a, Mali-G715, release build): bench screen of 64dp text at
60 fps, ~5.1 ms GPU / ~2.2 ms CPU per frame; normal demo screen ~4.5 ms GPU.
At 120 Hz (full redraws forced): bench ~3.2 ms GPU / ~1.8 ms CPU, demo
screen ~2.6 ms GPU; the GPU likely clocks higher at 120 Hz.

## Next

- [x] Text input + keyboard focus: single-line `text_input`, tap to focus,
      Android soft keyboard, caret.
- [x] Text input selection (shift+arrows/click, drag, select all), clipboard
      (arboard on desktop, in-app on Android), caret blink.
- [ ] Text input follow-ups: desktop IME composition, multi-line,
      keyboard-aware insets on Android, Android system clipboard and touch
      selection handles.
- [x] Rejected after measuring: curves inline in each band list, to drop one
      dependent load per curve. Text wall 113 → 109 µs on desktop, 3.41 ms
      unchanged on the Pixel 10a, for ASCII outlines growing 89 → 253 KB.
- [x] Status bar icon color: dark icons over a light `App::background`
      (API 30+).
- [x] `Embedded`: a dfui app drawn with a host's wgpu device into its
      texture, fed its winit events, e.g. a game HUD (Bevy 0.20 shares
      wgpu 30 and winit 0.30).
- [x] `dfui-bevy`: forwards `RawWinitWindowEvent`s, renders into an
      `Image` on a full-window UI node, reports `UiTookInput`; `orbits`
      example.
- [ ] `dfui-bevy` follow-ups: one overlay per window, skip unchanged
      frames, keep the overlay node out of Bevy picking.

## dfui-plot

- [x] `plot` with layers of aesthetics, stats and geoms: line (sharp or
      smooth), point, bar, boxplot, candle; mean/sum/count/min/max/box
      stats; nice ticks, grid and axis labels.
- [x] Legend: one entry per named layer (`Layer::name`) and rule.
- [x] Reference lines: `Plot::vline`/`hline` spanning the plot, with a
      color and legend name.
- [x] Per-layer row filter (`Layer::filter`); ungrouped layers take the
      palette by layer index, so series split into layers keep their color.
- [ ] Stable colors per group: grouped layers still color by rank among
      the groups present, so a missing group shifts the rest.
- [x] Tick labels: `Plot::x_format`/`y_format` from value and step, and a
      time axis (`Plot::x_time`) on whole minutes, hours, days or Mondays.
- [x] `Layer::gap(dx)`: a line breaks where x jumps, e.g. overnight.
- [ ] Hover crosshair and tooltip, pan and zoom with a reset (double click).
- [ ] Linked x axes between plots, for a tall chart over a short one.
- [ ] Facets, per-layer data, area and stacked bars, log scales.
- [x] `cargo bench -p dfui-plot` (800×500, two groups): bar/boxplot stats
      stay cheap (100k rows: ~1.8/3.8 ms); lines are bound by outline band
      building, ~1.6 ms at 1k rows, ~9 ms at 10k after one-pass bands.
- [ ] Lines past a few thousand points: decimate harder (2 points per px
      column), or cache them as `Shape`s while the data is unchanged.
- [ ] Cache stats between paints when the data is unchanged; only matters
      past ~100k rows.

## Color schemes

- [x] Sketch: `color_wheel` demo example. Curves across a wheel of the
      saturated colors, cut into steps of equal length and stretched to a
      minimum contrast, give the stops that fill a `Theme`.
- [x] Wheel angle by distance along the saturated ring, not Oklab hue,
      which rushed from azure to blue in a few degrees.
- [ ] Decide whether `wheel.rs` becomes a crate in `libs/` or part of core.
      It needs only `Color` and `Theme` so far.
- [ ] `Theme` has one accent: the second to fourth curves reach widgets only
      through `.accent(..)` and `.bg(..)` by hand.
- [ ] The wheel's surface holds only saturated colors, so light fills of
      green or yellow are neon; curves need a depth towards gray.

## Findings from a real app

From building a music player (dfui on Android and Linux: a
custom card-stack widget, background downloads, a playback service).

Android lifecycle and platform:

- [x] Leave the run loop on `MainEvent::Destroy`: Android runs on
      android-activity directly instead of winit, whose loop ignores
      Destroy and can't be created twice in a process. `run_android`
      returns on Destroy and runs again for a recreated activity.
- [ ] Packaging beyond cargo-apk: services and app Java classes can't be
      declared, so the app builds its APK by hand (javac, d8, aapt2
      compile/link, zipalign, apksigner). Ship that as a script/template, or
      fold it into the cargo-apk replacement (Tooling). Resources do work:
      busapp ships an adaptive launcher icon with `resources = "res"` and
      `icon = "@mipmap/ic_launcher"`, now described in `docs/android.md`.
- [x] JNI helper: `dfui::android::with_activity`; its module docs say how
      to reach app classes from native threads.
- [x] Logging: `log` + `android_logger`, documented in the README.

State and async:

- [x] A notify handle any thread can trigger to rebuild:
      `Notifier::notify()`, watched by `widgets::watch(&notifier, || view)`.
- [ ] Keep-alive / offstage children (an `IndexedStack`): state is keyed by
      tree position, so switching tabs drops the hidden page's state (e.g.
      its scroll offset).
- [x] Frequent background updates (download progress at 2 Hz) rebuilt the
      whole tree; now only the `store.view` or builder that shows them.
      See "Partial rebuild (CPU)".

Layout:

- [x] `min_width`/`min_height` modifiers and `fill()` (grow into the space
      left, zero basis and minimum) for flex boxes around a `scroll`, which
      otherwise grows to its whole list; `scroll`'s docs say so.
- [x] Crash when a container that held a layer (dropdown menu) loses all
      its children: taffy 0.15 keeps the layer in the leaf's hoisted list
      and panics on it when rounding. The layout gives such a container a
      fresh taffy node. Worth reporting upstream.

Custom widgets:

- [x] Public kinetic drag (`dfui::kinetic::Drag`: slop, release velocity,
      fling decay); `scroll` uses it.
- [x] `PaintCx::with_clip(rect, |cx| ..)`.
- [x] `PaintCx::measure` for text width/height in `paint`.

Text:

- [x] Ellipsis: `text(..).max_lines(n)`, and `Text::truncate` /
      `PaintCx::truncate` for custom widgets.
- [x] `Font::BOLD` (bundled DejaVu Sans Bold).
- [x] `text_input(..).password()`: a dot per char, no copy or cut.
- [x] Input type hints for the Android keyboard: `text_input(..).keyboard(..)`
      (text, number, email, url, password); password fields turn off learning.

Widgets:

- [x] Icon button: `icon_button(&shape)`, borderless, shrinks on press and
      springs back past its size; `icon(&shape)` without the button. Shapes
      (`Shape`) are stored once like glyphs and drawn into any rect.
- [x] `tabs` slots sized by their labels (plus a share of the spare width),
      so underline and taps match what's drawn; the selected label morphs
      to bold. Tab bars wider than the window still overflow (clipped).
- [ ] `tabs`/`segmented` styling: colors follow the `Theme`; label font and
      size are still fixed.
- [x] Progress: `progress(v)`, `stacked_progress` (several fractions in
      one bar, smaller on top), `wait_bar()` and `spinner()` for waits of
      unknown length.
- [x] Virtualized list: `list(model, row)` over a `ListModel` builds only
      the rows near the viewport, keeps the first visible row in place by
      key, and slides rows in, out and to new places (`docs/data-models.md`).
- [x] `table` (sortable columns) and `tree_view` (`TreeModel`, flattened
      into rows) on top of it.
- [ ] Data model follow-ups: selection by key, filter adapters, lazy tree
      children, paged remote data, horizontal virtualization for wide
      tables.
- [ ] List row: title, subtitle, trailing actions.
- [ ] Image fit modes and a placeholder (also under Image follow-ups);
      apps downscale covers themselves for lack of mipmaps.
- [x] Stroked SVG icons (Feather) as vectors: the music app parses them
      with usvg, turns strokes into fills and draws them as `Shape`s; dfui
      itself stays free of an SVG parser.

## Findings from a second app

From building bbteam (a Blood Bowl team manager on Android and Linux: card
deck, forms, a two-column game log, bottom sheets, dialogs, an image picker).

Bugs found and fixed:

- [x] Soft keyboard never opened: `set_ime` called `show_soft_input` from
      the render thread and Android cancelled every request
      (`onCancelled at PHASE_CLIENT_APPLY_ANIMATION`). It now runs on the
      Java UI thread, and the request is explicit (implicit ones are
      ignored once the user has hidden the keyboard).
- [x] Tapping the already-focused input didn't bring back a keyboard the
      user dismissed: `set_focus` only asked for it on a focus change.
- [x] Letters typed on some physical keyboards (the emulator's host
      keyboard) were dropped: their key character map gives no character,
      so only Backspace and arrows arrived. Falls back to the virtual
      keyboard's map.
- [x] `overlays()` wrapped its content in `grow(1.0)` instead of `fill()`,
      so no `scroll` inside an overlays host ever scrolled: it grew to its
      whole content and pushed the widgets after it off screen.

Android:

- [x] Editor view: `dev.dfui.EditorView` gives the keyboard a real
      `InputConnection` (`inputType` text, Gboard's toolbar shows). Its dex is
      embedded and loaded at runtime (`scripts/android-dex.sh`), so apps need
      no Java or packaging. `commitText` and deletes reach `text_input`.
- [ ] Editor view follow-ups: send the text and selection to the `InputConnection`, so
      predictions and autocorrect see context (`getTextBeforeCursor` is empty);
      verify composing on a device with the on-screen keyboard.
- [ ] Image picking needs app Java: an activity method that starts
      `ACTION_GET_CONTENT`, copies the result to app storage and calls a
      native method, which only resolves if the activity runs
      `System.loadLibrary` in a static initializer (NativeActivity loads the
      library itself). Offer `dfui::android::pick_image` or document the
      pattern; on desktop the app shells out to `zenity`.

Layout and scrolling:

- [x] Programmatic scrolling: `scroll(..).stick_to_end()` follows a log's
      newest line and `start_at(fraction)` jumps. A controller that scrolls
      to a given widget is still open if an app needs one.
- [x] A `scroll` with `shrink(1.0)` shrinks below its content on taffy 0.15
      without `min_height(0.0)`. The trap left is a column between the window
      and the scroll without `.fill()`: it grows to the content, as `scroll`'s
      docs say.
- [x] Equal-width buttons in a row need `.width(0.0).grow(1.0)`; `fill()`
      on each already does it, and its docs say so.
- [ ] Height-for-width leaves: a card whose height follows its width needed
      a custom `Widget::measure`; an aspect/height-for-width modifier would
      cover it.

Widgets:

- [x] Disabled buttons: `button(..).enabled(false)` dims and ignores input.
      Same for `icon_button`.
- [ ] `icon_button`'s 10px padding makes grids of icons sparse (16 roster
      slots wrapped onto three rows); and an inert slot drawn with `icon`
      is a different size from the buttons beside it. Expose the padding
      in the docs, or an inert `icon_button`.
- [x] Confirm dialog: `ov.confirm(cx, title, body, ok, on_ok)`.
- [x] Back handling for app screens: a public `on_back(f)`. A navigation
      stack is still open if a third app wants one.
- [x] `dropdown` with many options (30 races) runs off the window: the menu
      scrolls past a maximum height and opens at the selected option.
- [x] Chips: `chip(label)` and a tappable `choice_chip(label, selected)`.
- [x] Badge: `badge(child, label)`, a count over a corner of another widget.
- [ ] Numeric text input: `Keyboard::Number` shows digits, but there's no
      filtering or maximum length (a one-digit field keeps only the last digit
      typed, by hand).
- [x] `stateful_with(init, build)`: state from an initial value, for forms
      over existing data; it needn't be `Default`.
- [ ] The card stack (fold/unfold, kinetic scroll, shadows on the card
      above) is now copied in two apps: worth a dfui widget with a
      card-painting callback.
- [x] Color helpers: `Color::mix`, `lighten` and `darken`.

Theming:

- [x] `dialog`, `bottom_sheet` and `dropdown` are white with dark text on a
      dark app: they now follow the `Theme` (`docs/theming.md`).

## Findings from a third app

From building busapp (Innsbruck bus departures and a trip planner on
Android: stop search, live departures, line badges in IVB colors, a
force-laid-out line network, per-line stop lists and an OSM map).

Bugs found and fixed:

- [x] Crash leaving a page whose dropdown had been open (taffy 0.15 hoisted
      list, see Layout above). Not yet reported to taffy.

Patterns the app hand-rolled that belong in dfui:

- [x] Page scaffold: `page(title).back(f)` / `.menu(f)` puts an arrow
      (also run by Escape and Android back) or a menu button before the
      title, then the body; `heading` for the title text. `dfui::icons` has
      `menu`, `back` and `close`, stroked in code. `on_back`/`on_key` take no
      layout space, so they no longer add a gap where they're placed.
- [x] Polled sources: `polled(fetch, again)` streams a fetch repeated after
      the delay `again` picks per result; `blocking(work)` runs `work` on a
      thread with a `Wanted` check it can poll once nobody waits (not on
      the web); `Latest<T>` keeps a stream's newest item.
- [x] Results that outlive their node: `cached(&cache, key, fetch, build)`
      builds from a `Cache<K, V>` hit, or fetches once and stores the value
      (failures aren't stored).
- [x] Polyline strokes in core: `path::stroke(points, Stroke)` (polygons,
      for callers that clip them) and `Path::stroke`; square or round caps,
      bevelled bends. `dfui-map` uses it. The spinner keeps its own: a
      curved spiral of varying width.
- [x] Custom widget ergonomics: `EventCx::with_state` and
      `PaintCx::with_state` lend the state and the context together; a
      public `OnChange<T>` replaces the four private copies, for custom
      widgets that report a value. A closure stored in a variable before
      `future_builder`/`cached` still needs `|_: Scope|` spelled out.
- [ ] Public headless test driver: the dropdown crash was reproduced by
      tapping through real screens with `Bench` (`event`, `advance`,
      `shot`), but it is `#[doc(hidden)]`, has no system-bar insets (taps
      needed a −24 px offset against the device) and takes raw pointer
      events. A `tap(x, y)` with device-like insets, together with the
      `snapshot` item under Testing.
- [x] Label placement: busiest first, right of the point or else left,
      dropped if it would overlap a placed one, so more show when zoomed
      in: `dfui::Placer` (and `Rect::overlaps`), used by the network view
      and meteo's map. `dfui-map`'s street labels space same-named labels
      at build time instead, a different problem.
- [ ] Android location and permissions: busapp's `gps.rs` asks for the
      permission and keeps the providers updating through a `PendingIntent`
      nobody receives (no Java class), reading the newest fix once a
      second. A `dfui::android` helper would save the JNI.
- [ ] arm64 builds crash on x86_64 emulators when typing: the
      `EditorView` natives are registered by raw pointer and, under
      Berberis translation, ART calls the arm64 code as x86
      (SIGSEGV in `commitText`). Investigate; at least tell apps in the
      README's Android section to build `x86_64-linux-android` for the
      emulator.
- [ ] Release template: names and busapp share a workflow (tag → tests →
      signed `cargo apk build --release` → GitHub release, keystore in
      secrets). Document it in dfui's README or ship it as a template;
      covers "Release signing config" under Tooling.

Layout and widgets:

- [x] `button().flat()` only drops the shadow; the background stays
      `Role::Accent` and the child is centered. `Button::list_item` is the
      list row (surface color, ink text, child stretched and left, a pressed
      label kept in place); `flat`'s docs point to it.
- [x] Text in a `row` shrinks and wraps by default: a "5 min" label beside a
      long name broke onto two lines until `.shrink(0.0)`. Kept, as in CSS
      flex (long text should wrap); `text` and `shrink` document the fix,
      `.shrink(0.0)` on the short label with `.max_lines(1)` on the long one,
      and the `text_in_a_short_row` golden shows why it takes both.
- [ ] A fixed `.width()` on a `container` doesn't hold when the content is
      wider (min-content wins), so badges of "3" and "STB" differ in width.
      Flex behavior, but surprising; document next to `width`.
- [x] Readable text on an arbitrary background: `bg.readable(ink, white)`
      picks the higher WCAG contrast (`Color::contrast`). On five of
      busapp's line colors it picks dark ink where the app uses white.

Testing:

- [ ] `snapshot()` renders one frame, so `future_builder`/`stream_builder`
      never resolve in it and real screens can't be checked headless. Poll
      ready tasks before rendering (or take a frame count) so an app with
      stubbed sources can snapshot its actual screens.

## Findings from a fourth app

From porting invest_study (an ETF planner and a mortgage calculator, both
form-heavy with line charts) from egui. The port compiled almost at once;
the view as a function of one state made saving inputs trivial and
replaced egui's repaint polling with a `Notifier`. What it hand-rolled:

- [x] Number field: `number_input(value).range(..)` keeps the draft while
      it doesn't parse or is out of range (red), reports valid values, and
      clamps on Enter. invest_study's own version clamped every keystroke,
      so a year couldn't be typed from "2".
- [ ] `number_input` follow-ups: clamp on blur too (only Enter now), step
      with Up/Down or drag like egui's `DragValue`, formatting (decimals).
- [x] Setter boilerplate: `Handle::with` and `Handle::set` build the
      handler, so `on_change(h.set(|ui, v| ui.x = v))` replaces
      `move |cx, v| cx.update(h, move |s: &mut S| s.x = v)`.
- [x] Rows of editable entries lose their state when one is removed: key
      each row by an id kept in the entry (`Element::key` docs, `stateful`
      page, `keyed_rows_keep_their_state_when_one_is_removed`).
- [x] Checkbox: `toggle` stands in, but a form of options reads better
      with checkboxes.
- [ ] Striped grid of plain rows: `table` needs a `Keyed` model; a
      `grid(rows)` with column widths and a highlighted row would do for
      computed rows like a payment schedule. meteo's hour rows line up
      only by a fixed `width` on every cell; one too narrow wraps its
      text (unless `max_lines(1)`) and a shorter last cell shifts the row.
- [ ] Scroll to a child: `start_at(fraction)` only approximates "show the
      current row"; `reveal` needs its span in content px, which the app
      doesn't know.
- [x] A light button for list items: `Button::list_item`, see the third
      app's findings; meteo hit it too.
- [x] Children built conditionally: an `Option` converts into an `Element`
      (`cond.then(|| x).into()`); `None` takes no space or gap and keeps its
      slot, so later siblings keep their state.
- [ ] Async results into a model: the app drains an mpsc channel inside its
      `watch` build. A documented pattern (or a channel source that applies
      results to a `stateful`) for "spawn work, merge result into app state".
- [ ] dfui-plot gaps, see that section: pan/zoom, linked axes (legend,
      reference lines, filters and tick formatters are done).

## Findings from a fifth app

From meteo (github.com/LuisAyuso/meteo): daily and hourly forecasts for
Spain and Austria on a `dfui-map` of their regions, on the phone. The UI
came together quickly; `watch` + `Notifier` took worker-thread data with no
glue, `Element::key` gave each country tab its own map view, and
`wait_bar` was there for the rate-limit notice. dfui-map needed two changes
and the app worked around the rest:

- [x] `Map::fit(bounds)`: zooms in or out to show a rect, for a region
      view; `focus` only zoomed in on a point.
- [x] The view glides to a new focus or fit (450 ms, eased, zoom
      geometric). ponytail: centre and zoom move independently; van
      Wijk–Nuij zooms out mid-flight for long moves.
- [ ] Map scales for regions and countries: levels and tile sizes are fixed
      in metres for a city, so a country only draws in km units (see
      `libs/map/README.md`, Limitations). Derive them from the map's extent, or
      take the unit in `MapBuilder`.
- [ ] Map markers: meteo paints its weather chips with names on an
      overlay; which show is now `dfui::Placer`'s job (the selected one
      first, the rest as dots). A marker layer in `dfui-map` (points with a
      priority, drawn and hit-tested by the map) would still save the
      overlay and tap code it and the bus app's stops repeat.
- [x] State shown in bold, like tabs and segmented buttons: the selected
      radio's label, a dropdown's current option, a table's sorted column.
      A label emphasized by the tap that pressed it carries on from the
      press's weight instead of dipping back to regular.
- [ ] Sorting a `table` keeps the first visible row in place, as the list
      does across rebuilds, so the rows above it scroll out of view
      (`table_sort` golden); a re-sort should start from the top.
- [x] A scroll whose content shrank kept its offset past the end and
      showed nothing: meteo's city view after scrolling its town list. The
      offset is clamped to the content now (`scroll_shrinks` golden).
- [x] Text a hair wider than a fixed `width` measured two lines tall but
      painted on one (paint has 1px of slack, measure didn't), so it sat
      high in its row: meteo's "0.0 mm" columns. Measure has the slack too.
- [x] Map scale on taps: `on_tap_scaled` gets the scale (px per unit) with
      the point, so a tap radius in px needs no `Cell` out of the overlay.
- [x] Per-side padding: `padding_top`/`_right`/`_bottom`/`_left` over
      `padding`, instead of `style_mut()` and taffy's `LengthPercentage`.
- [ ] Icon rotation: `icon(..).rotate(deg)`. Wind direction is eight
      Lucide arrows, so only eight directions.
- [ ] Android app scaffold: each app copies busapp's `cdylib` crate type,
      `android_main` with `android_logger`, the INTERNET permission and the
      icon resources, and has to know cargo-apk needs `--lib` next to a
      desktop `main.rs`. An `android_main!(App)` macro and a template
      (with "Release template" above) would make it a few lines.

## Findings from a sixth app

From baeder (github.com/LuisAyuso/baeder): occupancy of Innsbruck's pools
over time, a list and `dfui-plot` charts on the phone, with a settings page
and an offline cache. `stream_builder` + `polled` + `Latest` carried all the
networking, and the charts were a few lines each. What it ran into:

- [x] Time on a plot's x axis: only plain numbers, so the app plotted
      "days ago" (−30…0). `Plot::x_time`, `x_format`, `y_format`.
- [x] Lines bridged the nights without samples; the app split them with a
      group per day plus `.color` so the groups kept one color.
      `Layer::gap`.
- [x] `docs/api.md` didn't list dfui-plot (nor dfui-media, dfui-bevy), and
      it wrote `&mut self` methods as `&self` (`Bench::event`), so code
      written from it didn't compile.
- [x] `svg2path icon.svg out/icon.path` made a directory named
      `icon.path`; a single file can now be written under its own name,
      and `cargo install --git` installs the tool without a checkout.
- [x] `button(..).color(Role::Surface)` kept white text: the content ink
      stayed `OnAccent` whatever the fill, so every caller (the dialog's
      Cancel too) colored its text by hand. `color` now picks a content ink
      that reads on the fill.
- [x] `Keyboard::Url` for a server address field.
- [ ] Bucketed stats next to raw x: a `Stat::Mean` line over hourly buckets
      plotted beside exact times needs the app to centre the buckets
      (`floor + 0.5`); a `Layer::bin(width)` could do it.
- [x] Header actions: `Page::action` adds widgets at the right end of the
      header.
- [ ] A writable app directory: the app took `AndroidApp::internal_data_path`
      and an XDG fallback on the desktop by hand to keep settings and a
      cache. A `dfui::data_dir()` would save every app that.
- [ ] `Bench::settle` doesn't wait for `blocking` work, which runs on real
      threads while the bench clock is virtual; screenshots of loaded data
      needed `thread::sleep` and `advance` in a loop.

## Findings from a seventh app

From news (a reader for Spanish, Austrian and European feeds over SQLite):
a newspaper look in a custom serif font, a hero title that flies from the
list into the article page while morphing to bold, and an Android build.
What it built by hand:

- [ ] Per-glyph outlines from `PaintCx`: its `Text` is private, so the hero
      kept its own `Text::default()` in a thread local for `glyph_paths`
      and `line_height`, and had no way to get a font's ascent.
- [ ] Word positions of a wrapped layout: `TextLayout::glyphs` is private,
      so the app re-implemented the greedy wrap to know where each word
      lands, measuring at 1000 px because `layout` rounds widths up to
      whole px. A wrap that drifts by a word from dfui's makes the title
      jump at the end of the flight.
- [ ] `Label::emphasized` morphs only the bundled DejaVu; with any other
      regular/bold pair it switches font halfway. The app morphed the pair
      itself with `Morph`, which worked well for Noto Serif.
- [ ] A shared-element (hero) transition: the app drew the flying title in
      a `Layer::Parent` widget over the page while the in-flow slot stayed
      empty, shared the slot's rect through an `Rc<Cell<_>>`, and asked
      one frame past landing so the slot paints in place. Words that change
      line between the two layouts need care (runs move together, a run
      joining the line above fades while it crosses).
- [ ] Opacity of a subtree (see the framework comparison): the article
      page "fades in" under a paper-colored cover whose alpha falls.
- [ ] A page over a list that keeps the list's scroll: switching what
      `stateful` returns dropped the list's state, so Back came to the
      top. `overlay(page)` sized the page to its content height, not the
      window, so the app wrote a `Layer::Parent` cover that fills its
      parent and stops the pointer. A stacked-page navigator, or an
      `overlay` that fills, would do it.
- [ ] Foreground events: an app left in the background and reopened is
      never told, so a "refresh after 6 h" check ran on a thread every
      15 min. An `App::resumed` (or a `Notifier` for it) would do.
- [ ] `jni_str!`/`jni_sig!` expand to `::jni::…`, so `dfui::android::jni`
      can't be used on its own: the app added `jni = "0.22"` beside dfui
      to open a URL with an `ACTION_VIEW` intent. An `android::open_url`
      helper would save that for the common case.
- [ ] A writable app directory (see the sixth app): again
      `AndroidApp::internal_data_path` on Android and the working
      directory on the desktop, by hand.

## Findings from a framework comparison

From uibench (~/code/uibench): one agent per framework built the same fleet
monitor in dfui, egui, iced and Slint. dfui used the least CPU on live
updates (37 ms/s against 51–999), but its agent spent the most tokens:
160k against 96–116k. The code took one try (one compile error); the
difference is reading. It took in 175 KB of tool output against 25–74 KB
for the others, which the model already knows from training. Where it went:

- [x] An output reporting a 0 Hz refresh rate (headless sway) made every
      animation panic in `Duration::from_secs_f64`; it falls back to 60 Hz.
- [x] Orientation, ~85 KB: the agent read `docs/api.md` whole (51 KB, the
      largest single read) and `docs/architecture.md` (15 KB), plus README
      and examples, before writing a line. `docs/apps.md` (5 KB) is now the
      entry for app authors, and `AGENTS.md`, the README and `api.md`'s
      header send them there and say to search `api.md`.
- [ ] A side panel, ~43 KB of source: `drawer` is modal, 280 px and left
      edge only (its slide-out also only ran when opened from a handler), so
      the agent read `overlay.rs`, `layout.rs`, `widget.rs`, `button.rs` and
      the runtime's dispatch to hand-roll a 360 px right-hand panel. Gaps
      behind it:
  - [x] A non-modal panel with a set width: `side_panel(child, width)`,
        over the right edge of its parent. `drawer` is still left-only.
  - [ ] An animated offset/translate for a widget: the panel slides by
        returning its offset from `Widget::scroll` and calling
        `request_placement`.
  - [x] Its content blocks pointer events below it, as overlays' content
        does.
  - [x] State-driven overlays: `Overlay::open(bool)` keeps one in the tree
        and slides it in and out, without the `Overlays` host.
- [x] App-driven state, ~19 KB: `stateful` can't be changed from a timer or
      worker, and nothing says what to use instead; the agent read
      `stateful.rs`, `builder.rs`, the concepts page and
      `docs/async-and-state.md` before settling on `Arc<Mutex<Model>>` +
      `Notifier` + a root `watch`, which rebuilds the whole view on each
      update. `Store<T>` is that pattern as a type (`view`, `update`,
      `with`, `set`), and `docs/apps.md` says which of `stateful`, `Store`
      and the builders fits.
- [ ] Animation primitives, ~9 KB (`progress.rs`, `anim.rs`):
  - [x] `progress` eased over a fixed 250 ms: `Progress::ease`.
  - [x] A repeating pulse on a plain box: `Container::pulse(period)`.
  - [ ] Opacity of a whole subtree, animated or not: `pulse` fades only the
        container's own fill and border.
- [x] Initial window size, ~5 KB: greps through `lib.rs` and
      `runtime/winit_app.rs` to find there's no way to ask for 1280×800.
      `App::size`.
- [x] Theming: the agent read `src/theme.rs` to set a custom palette;
      `docs/theming.md` wasn't found from the entry points it read. The
      app guide shows a palette and links it.
- [x] Checkbox (again, see above): a toggle stood in. `checkbox`.
- [ ] Memory: a bare spinner app peaks at 329 MB RSS on NVIDIA/Vulkan
      against Slint's 164 MB on GL; see how much is the driver.

After `docs/apps.md`, `Store`, `side_panel`, `pulse`, `checkbox` and
`App::size`, two fresh agents built the same app with 121k and 113k tokens
(from 160k; iced 116k, egui 105k, Slint 96k), reading 104 and 97 KB, with
no dives into dfui's source and 30% less code. What's left:

- [ ] Both still read `docs/api.md` whole (54 KB, over half of what they
      read): they came in through the README, not `AGENTS.md`, and one read
      beats twenty searches when writing a whole app. Split the index: an
      app-facing file (app, widgets, state, theme, models, ~25 KB) and one
      for custom widgets and internals (`widget.rs`, paths, kinetic, bench,
      embed, GPU, ~17 KB) and the libs (~9 KB).
- [x] Live-phase CPU "rose" from 37 to 53–57 ms/s: a low first sample.
      Interleaved runs put the original app at 49–56 on dfui before and
      after `fe4b9ea`, level with the reruns. Profiling showed 12% of the
      CPU in SipHash on node-id maps; `IdMap` (`0abb6ed`) took the
      same app's live-phase median from 52 to 47 ms/s over 5 alternating
      runs, with filter and drawer unchanged within the ±8 noise.
- [x] Node ids, text cache keys, measure keys and shape keys hash with
      `IdHasher` (multiply-xor, 8 bytes a step) instead of SipHash:
      cached text layout 100 → 61 ns, 1000-card frame and edit −15%,
      list/table frames −3 to −12%.
- [ ] A dark theme preset: setting `background`, `surface`, `ink` and
      `accent` left `selected`, `track`, `outline` and `divider` light, and
      the dropdown unreadable. `Theme::dark()`, or derive those four.
- [ ] `Dropdown` takes no width and sizes to its label.
- [ ] `list` animates inserts by default (450 ms), so rows slide in with
      every loaded batch and filter step; one agent turned it off. Consider
      not animating a batch that arrives in one rebuild.

## Findings from gui-bench

[gui-bench](https://github.com/zortax/gui-bench) drives a dashboard
(228 + 11 × rows elements) under a headless compositor; dfui's app is in
its `apps/dfui`. At 1000 rows dfui trailed iced and zgui on every
response that rebuilds, on resize and on the live chart.

- [x] Hover was invisible on dark fills: the 10 % dim of a dark sidebar
      is ~4 color levels, so the first visible frame came 40 ms in. Buttons
      now blend their content color in (a state layer), and the fade starts
      a frame back so the answering frame already changes: hover-nav
      42 → 6.7 ms, level with iced.
- [x] VRAM 216 → 68 MB: the device asks for `MemoryHints::MemoryUsage`
      (iced does too); the default reserves large blocks up front.
- [x] Desktop created the instance with every backend, so the unused GL
      one loaded Mesa and LLVM: +130 MB RSS. It asks for
      `Backends::PRIMARY` and falls back to all only without an adapter.
- [x] Any `Store` or `stateful` change rebuilt the whole tree: at 1000
      rows (11k nodes) a live tick that changes four labels cost 23 ms
      (flatten 4.7, drop 3.1, `Layout::measure` 10.6, place 1.0, paint
      2.6). Now only the owner's subtree rebuilds and layout checks only
      its styles: 24 → 7.2 ms a tick with paint, 87 → 31 ms at 3000 rows.
      The rest is per-frame passes over every node (walk, place, taffy's
      rounding, paint); see the next items.
- [ ] The dashboard keeps all its UI state in one root `stateful`, so
      opening the export menu or the compare toggle still rebuilds the page.
      Small `stateful`s for those would rebuild only themselves.
- [ ] Low priority: `Layout::measure` now checks only rebuilt ranges, so
      the re-check of unchanged nodes only costs when an app rebuilds from
      the root: ~0.1 µs a node (0.9 of 3.1 ms at 1000 cards, `frame/edit`),
      mostly the id lookup and `Style` compare. Comparing children without
      the `Vec` clone measured no change. If it matters: reuse the kept
      node by index when the ids line up, skipping the lookup.
- [ ] Per-row cost grows with size (13 → 23 → 27 µs at 300 → 1000 → 3000
      rows), and a redraw with nothing rebuilt still walks all nodes
      (7.5 ms at 33k nodes): skip subtrees outside the viewport.
- [x] Resizes are laid out once per loop pass (desktop, web, Android)
      at the last size, not per `Resized` event: a drag sent several a
      frame, each a full relayout.
- [ ] Resize at 1000 rows: 48 ms CPU a frame against 9–17 for the others;
      re-measure on gui-bench after the change above. One resize at 1000
      cards (`frame/resize`) is 7.5 ms, 6.9 in taffy relaying out every
      node; text measure is 0.6 of it, and labels that don't wrap could
      keep their size instead of reshaping.
- [ ] Heap grows ~25 KB per row (11 nodes): 14 → 88 MB from 30 to 3000.

## Findings from a seventh app

From building comics (a fullscreen PDF/EPUB/CBZ reader for a Surface tablet
on Linux: a MuPDF render thread, a cover grid, a page view with drag, tap and
long press, and a floating toolbar; portrait and landscape through GNOME's
auto-rotate).

Input:

- [ ] Taps fall through to siblings below: dispatch offers a pointer event
      to every widget under it, topmost first, until one stops it, and
      `button`/`icon` never stop. A toolbar over a full-screen page turned
      the page on every button tap (and "Prev" undid itself). The app wraps
      the toolbar in a widget that stops pointer events in its box.
      `block_pointer(child)` (0.3.1) is that widget, and `apps.md` states
      the rule. Left: stop in tappables once they handle an event, a
      behavior change for a minor release.
- [ ] Gestures in custom widgets: `Tap` is `pub(crate)` and there's no long
      press or double tap. `EventCx::request_frame_at` (0.3.1) now asks
      for the frame, but `PaintCx` still can't `update` state, so the long
      press still requests a
      redraw on down, checks the time in `paint`, and fires through an
      `Rc<RefCell>` plus a `Notifier`. A public `Tap` with long press and
      double tap, `EventCx::now`/`request_frame_at`, and updates queued from
      `PaintCx` would keep such state in `stateful`.
- [x] Window app id on Linux: without one GNOME showed the installed app
      as "Unknown" with no dock icon. `App::app_id` (the executable's name
      by default) sets the Wayland app id and the X11 class.
- [x] Quit: no API to close the app, so "Close app" and Escape on the root
      screen called `std::process::exit(0)` and skipped teardown.
      `dfui::quit()` ends the event loop.

Layout and widgets:

- [x] Window scale factor isn't public: the page renderer needed physical
      pixels and guessed 2. `PaintCx::scale()`.
- [ ] No viewport size in `view`: one page or two depends on portrait vs
      landscape, so the page widget learns it in `paint`, stores it in a
      cell and notifies, costing a rebuild per rotation. A
      `layout_builder(|size| ..)` or the window size in `BuildCx`/`Scope`.
- [ ] `image` has no fit mode: contain, cover, fit width or fit height each
      needed a custom painting widget. `image(..).fit(..)`.
- [ ] A wrapping `row` in an auto-width centered parent doesn't wrap; it
      overflows the window until `max_size.width = 100%` is set on it and
      its parent. `max_fill_width()` and `max_width` (0.3.1) do it in one
      call, and `apps.md` says so; clamping by default would change layouts.
- [x] `Styled` lacked `absolute()`, insets and `max_width`; the app
      edited taffy styles by hand and tripped on `min_size`/`max_size`
      taking `LengthPercentageAuto`, not `Dimension`. `absolute`, `inset`,
      `inset_top`/`_right`/`_bottom`/`_left`, `max_width`, `max_fill_width`.
- [ ] Content color on a non-accent button: in `button(..).color(Role::Surface)`
      labels and icons keep the `OnAccent` color (dark on a dark surface)
      until each gets `.color(Role::Ink)`. Derive content from the button's
      role (`Color::readable` could pick it). `.flat()` under the third
      app was hit again here, and the dark theme preset above: this app
      spelled out all twelve colors.

State and testing:

- [ ] `watch` takes one notifier: the app reuses its render thread's for UI
      changes too, so each rendered page rebuilds the reader and each cover
      the whole grid. `Store<T>` (written meanwhile) covers the UI state;
      several notifiers per `watch` would cover the rest.
- [ ] `Bench` again (see the public test driver above): screenshots in both
      orientations and a regression test for the fall-through bug came from
      it. Missing: a way to save `Pixels` as PNG (the app borrowed MuPDF's),
      and widgets can't read the bench's virtual clock, so the long-press
      test sleeps in real time.

Worked well: `svg2path` converted Lucide's stroked icons on the first try;
`Notifier` + `watch` fed a render thread cleanly; `Bitmap`s built off the UI
thread; wrapping rows gave the cover grid its column count in either
orientation; rotation needed nothing, as it arrives as a resize.

## From the code review
- [x] Shape storage: equal shapes share one copy, and shapes not drawn for 600
      painted frames give their space back.
- [ ] Android editor: `deleteSurroundingText` ignores text after the caret; no
      `setComposingRegion` or `setSelection`.
- [x] Late `with_activity` calls on a destroyed activity are safe (`AndroidApp`
      keeps its reference alive); the editor view no longer outlives the activity.
- [x] Sources faster than a rebuild hung the UI: `drive` re-polls only new
      tasks, `stream_builder` drains at most 1024 items per poll, and wakes
      are handled in `about_to_wait`.
- [x] A touch cancelled by the system left a tooltip stuck: a cancel now ends
      with `Leave`, like a lift.
- [ ] Tab bars can't scroll when their labels don't fit (`segmented.rs`).
- [ ] Long functions: `Runtime::dispatch`, `Renderer::new`, `Renderer::draw`,
      `layout::measure`, `text_input::event`.
- [ ] List ghosts are recognized by `position == Absolute` (`Slot::inert`);
      use an explicit flag.
- [ ] Test hooks in production code: `ime_requests` on `Runtime` and the
      settable clock. `Bench`, `GpuBench` and `snapshot` are `#[doc(hidden)]`.
- [x] Public API: `Event`, `Key` and `Keyboard` are `#[non_exhaustive]`.
      `taffy` stays re-exported (`Widget` speaks its `Style`), so a `taffy`
      upgrade is a dfui breaking change.
- [x] `Shape::from_bytes` returns `None` on a bad or truncated file.
- [x] Crate metadata, MSRV (1.90, from wgpu) and an `include` list for
      `cargo package`.
- [x] Startup failures exit with a message, invalid fonts fall back to the
      default, and `Bitmap`'s size check can't overflow.
- [ ] Duplicated cubic-to-quadratic splitting in `outline.rs` and `svg2path`.
- [ ] Tests: goldens only run on the reference machine (a tolerance or a pinned
      software GPU would let CI run them); pattern tests use fixed coordinates.
- [x] Benches for `list`, `table` and typing (`cpu`: `list/*`, `table/*`,
      `typing/*`).
- [x] Ran the CPU benches on the phone (Pixel 10a), `8794249` against
      `f1da067` (before the partial-rebuild work): 1000 cards frame
      10.6 → 5.4 ms, edit 11.5 → 6.3 ms, scroll 1.15 → 0.42 ms; a keystroke
      above 100 cards 556 → 110 µs; cached text layout 121 → 51 ns;
      `list`/`table` at 1000 rows −9 to −22%. At 100 000 rows `list` is
      unchanged and alternating runs put `table/frame` at +5% (1.21 →
      1.28 ms) and `frame_sorted` at −11%. `frame/resize/1000` is 8.3 ms.
      Run variants alternately: the phone warms up, and a second run
      read up to +36% slower.
- [ ] Docs: 178 undocumented public items; `site/pages/concepts.md` is a stub.

## Design rules

From `docs/design-rules.md`, measured with `cargo test -p dfui audit --
--nocapture` against Material, Fluent, Apple's HIG and WCAG 2.2.
The audit asserts the rules marked done.

- [x] `outline` was 2.64:1 on white, below WCAG's 3:1 for non-text; now
      `0x8a8f9f` (3.23), and a test holds the non-text pairs to 3:1.
- [x] The slider thumb is edged by `outline` instead of `track` (1.43:1).
- [x] `checkbox` keeps its 20 px box in a 24 px target (WCAG 2.5.8);
      chips are a fixed 24.
- [ ] No control but `icon_button` reaches 44 (HIG) and none reaches
      Material's 48. A density setting would give touch platforms larger
      targets than pointer ones.
- [x] Buttons, fields, dropdowns, segmented buttons and tabs share one
      40 px height (`CONTROL_HEIGHT`), with their text centered; they were
      37–42 px and moved by a pixel with position.
- [x] Widgets take text sizes, radii and durations from `tokens`: five
      sizes from 12 (badges were 11), four radii, three durations (eleven
      before). The audit fails on a literal in `src/widgets/`.
- [ ] Follow the system's reduce-motion setting, scaling `tokens::motion`
      (Android `ANIMATOR_DURATION_SCALE`, `prefers-reduced-motion` on web).
- [ ] Line heights per text size in `tokens::text`, and apps' own text on
      the scale (the demo still uses literal sizes).
- [x] Concentric corners: dropdown menu rows 6 → 4 (menu 8, padding 4),
      the segmented indicator 7 → 6 (track 9, padding 3).
- [ ] The focus ring uses the app theme's `accent`, not the local theme's,
      and nothing checks its contrast where it is drawn.
- [x] A row too short for a `segmented` and a `dropdown` shrinks them
      (segments down to their bold labels, the dropdown's label to "…")
      instead of running past its edge. The audit checks that every node
      stays inside its parent unless it scrolls or is a layer.
- [ ] The audit asserts target size, control height, tokens and
      containment; contrast and type rules join it as they are fixed.

## Design studies (need discussion before code)

- [x] Global state management: messages removed; `provide` injects
      values and services, `stateful` owns UI state, builders read async
      sources (`docs/state-management.md`, "Decision").
- [x] Web port: WebGPU in a canvas, GPU setup polled as a future,
      `web_time`, in-app clipboard, `dfui::sleep` on event-loop timers. Docs
      site with a live example per widget, deployed to GitHub Pages
      (`site/`, `scripts/site.sh`, `.github/workflows/pages.yml`).
- [ ] Web follow-ups: each example is ~2.2 MB of wasm before `wasm-opt`
      (CI doesn't run it yet); the demo's job runner uses OS threads, so the
      demo itself isn't on the web; system clipboard and IME on the web;
      write the site's introduction and concepts pages.
- [x] Partial repaint (GPU): scissored retained canvas, per-node damage
      from a scene diff, idle frames skipped (`docs/rendering.md`). Still to
      measure on the phone against the Bench baseline.
- [x] Partial rebuild (CPU): a change rebuilds and flattens only the
      subtree of its `stateful`, builder or list (`docs/tree.md`). Paint
      still covers the whole tree. Layout is incremental: the taffy tree is kept
      and only changed nodes are dirtied (1000-card edit frame 35 → 11 ms),
      and redraws without a rebuild skip taffy (scroll frame 31 → 6 ms).
- [x] Skip off-screen scroll content when painting: subtrees outside their
      clip that hold no layer are neither walked nor painted.
- [x] Layout rounds boxes in its `Measured` copy and taffy's own
      rounding pass is off: it visited every node per layout (menu click
      at 3000 rows 19.5 → 10 ms).
- [x] taffy builds without grid, float, calc and content size: every
      rebuilt node clones and compares a `Style`, and grid's fields made
      that most of a sort at 3000 rows (71 → 51 ms).
- [x] Layout after a rebuild reads widgets only in the rebuilt ranges,
      plus leaves taffy measures again; the rest comes from flat arrays
      and taffy nodes kept per index (a 10 Hz live tick at 3000 rows
      9.9 → 4.3 ms, so it no longer drops a frame).
- [ ] Layout still copies every node's box after a rebuild, and placement
      places every node (about 1.5 ms together at 33k).
- [x] Wheel turns, pointer moves and finger moves are dispatched once
      per event-loop pass (desktop and Android): a wheel glide at 3000
      rows placed the tree per event, fell behind and the compositor
      dropped the connection. `Embedded` stays per event, as the host
      needs each answer.
- [x] Placement reads flat per-node `Kind`s and walks only to widgets
      that `scrolls`: a hover at 3000 rows (33k nodes) 7.3 → 1.1 ms.
- [ ] Pointer moves still place every node (flat, about 1 ms at 33k).

## Framework

- [x] Node ids hash the widget's type: a different widget at the same slot
      is a new node, so a builder's task, a stateful's state and focus
      don't pass to it (`docs/tree.md`, Identity).
- [x] `src/runtime/stress.rs`: random trees and edits, checked after every
      step for state and tasks of the right node, focus, unique ids and
      partial rebuilds equal to a full flatten. On proptest, so failures
      shrink to a small tree and few steps.
- [x] Siblings with the same key and type: each repeat gets its own id,
      by its order among the repeats, and debug builds warn once with the
      widget type. Keys are hashed with their type, so keys of different
      types never collide.
- [x] `OneOf2`..`OneOf4`: arms of a `match` are distinct nodes even with
      the same widget type, as in SwiftUI, Compose and Xilem. Opt-in: plain
      branches of one type still share state, as in React and Flutter.
- [x] Stress test: lists, scrolls, popups, dialogs, typing, keys, Tab and
      frames on a test clock are in the generated trees and steps.
- [ ] Stress test: an identity oracle for content inside overlays (only
      the bookkeeping is checked there), and duplicate keys in a list's
      model, which its own height and animation maps don't separate.

- [x] Paint animations: `Animated<T>` eased by `PaintCx::now`, looping via
      `request_frame` while running; button hover/press fade.
- [x] Path morphing (`anim::Morph`): glyph or polygon outlines, drawn by the
      glyph renderer; demo morphs rect ↔ hexagon and D ↔ O.
- [x] Weight morphs pair corner to corner: segment counts differ between
      regular and bold (n: 16 vs 19), and pairing by index slid stem
      corners along their edges, notching them halfway.
- [ ] Morph any glyph into any other: corner counts differ, so pairs fall
      back to index pairing; a curve-matching pass (Sederberg & Greenwood
      1992, dynamic programming) would replace it.
- [ ] Move the hybrid morph from `demo/examples/glyph_lab.rs` into
      `anim::Morph`: dense DP with corners pinned, cutting the exact curves.
      It tears about half as often and keeps corners. Skeleton strokes are
      the candidate for topology changes and a pen animation.
- [x] Masked paths (`PaintCx::path_masked`): the pen in `glyph_lab` reveals
      the real outline, so its edges match the rendered glyph.
- [ ] Tune the pen route in `glyph_lab` (`plan`): E, G, J, Q, g, 9 start
      away from where a hand would.
- [ ] Morphs across topology changes (O → C): an unpaired hole shrinks to
      its centre but can leave the outer contour on the way, showing as fill.
- [ ] Layout animations (size/position): need a rebuild or relayout per
      frame while running. List inserts, removals and moves animate
      without one (FLIP offsets).
- [x] Timed wakeups (`PaintCx::request_frame_at`): the caret blink sleeps
      between toggles instead of painting every frame.
- [x] Theming: `Theme` of named colors, from `App::theme` or `provide`
      (`docs/theming.md`). Sizes and fonts are still per-widget.
- [x] `text_input` placeholders were `ink` at 40% opacity, about 2.4:1 on
      the default theme's surface; they are `muted` now, 4.9:1.
- [x] Images: app-decoded `Bitmap`s, a texture and draw each; demo
      gallery downloads from placehold.co.
- [ ] Image follow-ups: mipmaps, fit modes (contain/cover), a decode
      thread pool.
- [x] Async: `future_builder`/`stream_builder` polled on the UI thread,
      woken through the event loop, cancelled with their node.
- [ ] Async follow-ups: task modifier on `stateful` (results into its own
      state), async event handlers (`cx.spawn`), sync provider reads in
      `stateful` builds, Suspense-style boundaries.
- [x] Pinch: two fingers drive one pointer at their midpoint plus
      `Event::Pinch`; ctrl+wheel and touchpad pinch on desktop.
- [ ] Multi-touch follow-ups: a two-finger touch held still and released
      still taps what's under it unless a widget captures; no rotation.
- [ ] Maps (`libs/map/`, `dfui-map`, on crates.io): OSM geometry cut into
      quadtree tiles of `Shape`s; numbers and limits in `libs/map/README.md`.
      Runs on the phone (`osm_android`, the bus app). Maps save to bytes,
      keep lines by their middle and carry levels of detail; tiles stream
      in under a per-frame budget, coarser levels standing in. 8–12 ms GPU
      frames on the Pixel. Next: golden tests, labels stored as text,
      fling after a pan.
- [x] Full-screen layers: `screen` and `backdrop` cover the system bars
      too, content padding itself by `insets()`; the bus app's map runs
      under translucent bars.
- [x] Kinetic scrolling: a released drag flings with exponential friction,
      stopping at the edges; re-placed per frame via `request_placement`.
- [ ] Horizontal scroll; overscroll bounce/glow.
- [x] Widget library: checkbox.
- [x] Layers: widgets that float above the tree outside its layout
      (`Widget::layer`); `dialog`, `drawer`, `bottom_sheet`, `snackbar`,
      `tooltip`, `dropdown`.
- [x] Overlay host (`overlays`, `Handle<Overlays>::show`, `Shown::close`):
      slide in and out, removal after the exit animation on a `sleep` timer.
- [x] Escape (Android back) dismisses the topmost overlay
      (`Event::Back`); snackbars shown through `Overlays` queue, one at a
      time.
- [x] Layer follow-ups: the dropdown's menu slides open and shut; closing
      a snackbar pulls the queue forward; popups and tooltips flip to their
      anchor's other side (or shift sideways) to stay in the window; tooltips
      show on a long press and linger; anchored popups hide with their
      anchor when it is scrolled away.
- [x] Slides clear the window by the content's own distance (bottom
      sheets and snackbars were off-screen for most of their motion), and a
      flipped dropdown menu unrolls out of its field (`Widget::scroll` gets a
      `Placement`: clip, resting box, anchor).
- [x] `bottom_sheet` runs past the window's bottom edge, so only its top
      corners show rounded.

## Text

- [x] Multiple fonts: app-supplied `Font` bytes (bold/italic are just more
      fonts), glyphs keyed by (font, glyph id), fallback to the default font.
- [x] Shaping with harfrust (read-fonts replaces ttf-parser): GPOS kerning,
      ligatures, marks, Arabic joining. Each word is shaped on its own.
- [ ] Bidi (unicode-bidi): mixed-direction lines come out in logical order.
- [x] Caret moves, deletes and snaps by grapheme in `text_input`
      (unicode-segmentation), never between a base and its mark or inside an
      emoji; inside a ligature it sits at an even split of the glyph.
- [ ] Fallback chains beyond the default font (emoji, CJK), system fonts.
- [ ] Line breaking beyond spaces (long words/URLs).
- [ ] Adaptive cubic→quadratic split for CFF fonts (fixed 4-way split today).
- [ ] Test with variable fonts / overlapping contours.
- [ ] True signed distance (cubic solve) if text outlines/glow/blurred shadows
      are needed; current shader computes coverage only.

## Performance

CPU baseline (`cargo bench`, desktop): one frame of rebuild + layout + paint
+ diff costs ~265 µs for 10 cards and scales linearly (~32 µs/card, 32 ms
for 1000). Laying out a 300-char paragraph: ~34 µs uncached (shaped), ~0.1 µs cached.

2026-11-08, `be2b81e` against `bedc189` on desktop (alternating runs): no
regression; every CPU frame bench is within the run-to-run noise (up to ~10%
at 1000 cards) and `gpu/cards_10` and `gpu/text_wall` are unchanged. Not yet
repeated on the phone.

2026-11-26, desktop: a virtualized list still costs O(n) per frame.
`list/frame` 263 µs at 1000 rows, 9.7 ms at 100 000; `list/scroll` 131 µs →
950 µs. `table/frame` 400 µs → 10.2 ms, 439 µs → 12.8 ms sorted (each
rebuild sorts the whole model). A keystroke (`typing/cards`) costs 16 µs
alone and 872 µs above 100 cards, since every change rebuilds the whole view.

- [x] Cheaper list rebuilds: hashing every key was ~90% of a 100 000-row
      rebuild, so the key index is reused while the keys are unchanged and
      `diff` only visits on-screen rows. `list/frame` 8.25 → 0.55 ms,
      `list/scroll` 699 → 120 µs, `table/frame` 7.86 → 0.72 ms at 100 000.
- [ ] List frames still O(n): reading every key to spot a change and the
      height prefix sum (~0.5 ms at 100 000). Needs a change version on
      `ListModel` and summed heights to go away.
- [ ] `table` sorts the whole model on every rebuild (2.7 ms sorted vs
      0.72 ms unsorted at 100 000): keep the order until the sort or keys change.

- [x] Cache text layouts per (text, size, width), evicted after an unused
      frame. Cut frame CPU ~82%.
- [x] Cheaper layout misses: shaped words are cached at size 1, so changing
      text only shapes what's new (changing label 7.9 → 2.2 µs desktop, 6.7 → 2.5 µs Pixel 10a).
- [ ] Word cache limits: it caps entries (4096) but not bytes, so skip very
      long words; add a test for the clear when full.
- [x] Run the benches on the phone (`scripts/android-bench.sh`): partial
      frame ~44× cheaper than full on Mali. Still unmeasured in the real
      app: canvas copy and `LoadOp::Load` bandwidth.
- [x] Cheaper shadows: drawn as a ring around the opaque shape on top of
      them (`gpu/cards_10` 156 → 133 µs desktop; no measurable change on
      the Pixel 10a in A/B runs).
- [x] Paint culling: nodes whose box (plus a 48px overdraw margin for
      shadows) is outside their clip aren't painted. 1000 cards: edit frame
      12.1 → 8.5 ms, scroll frame 4.6 → 1.2 ms (desktop).
- [x] Upload only the outline spans that changed, not the whole store.
- [x] Flatten once per rebuild: ids cached, other passes re-walk the tree
      (`docs/tree.md`). Pointer move −57%, scroll frame −21% at 1000 cards.
- [x] Pointer events visit only the nodes under the pointer, the ones it
      just left or pressed, and layers; the walk skips other subtrees.
      Pointer move at 1000 cards 282 → 4.3 µs (a linear scan of the boxes
      is what's left).
- [x] Profile 120 Hz: Pixel 10a at 120 Hz with every frame forced to a full
      redraw holds 120 fps; Bench screen ~3.2 ms GPU / ~1.8 ms CPU, main
      screen ~2.6 ms GPU / ~2.3 ms CPU, against an 8.3 ms budget.

- [x] The present pass (canvas → screen, since the HDR work) against the old
      canvas copy, Pixel 10a at 1080×2400, GPU timestamps around each: copy
      148–165 µs, present pass 187 µs from the half-float canvas and the same
      from an 8-bit one. So ~30 µs more a frame, and the half floats are free.
- [x] One submit per frame: draw and present go in one encoder. The timer
      had spanned two submits and the idle gap between them, which on Android
      is large: `gpu/text_wall_partial` read 550–590 µs, now 237 µs, the same
      as before the HDR work once its untimed copy is counted (65–73 µs +
      ~155 µs). Full frames unchanged: `cards_10` ~2.3 ms, `text_wall` ~3.7 ms.

GPU optimization opportunities, from reading `shader.wgsl` (unmeasured;
time each with `GpuBench` and `scripts/android-bench.sh` against the
baseline above, and use `DFUI_SHOW_COST` to see what a screen is bound by):

- [x] Rejected after measuring: 24 vertices per instance. Cutting holed
      shadows into up to four strip instances on the CPU (`clip` per strip)
      let every instance draw 6 vertices, a 4× smaller vertex load. Pixel 10a
      A/B, alternating binaries: no difference outside the ±10% run-to-run
      noise; these screens are fragment- and bandwidth-bound.
- [ ] Fewer varyings per vertex (~28 floats today, written to memory per
      vertex on Mali). Less than it looked: `border_color` carries a glyph
      mask's band header (integers) and the canvas is now half float, so
      only `rect` → `vec2` and `color` → two `pack2x16float` words remain,
      28 → 24 floats. Vertex-side work measured as noise above; low value.
- [ ] Guard `cost += 1u` in `ray_coverage` with `if show_cost`. Likely a
      no-op: `show_cost` is an override constant, so the pipeline is
      specialized and `cost` is dead code when it's off.
- [ ] Shape anti-aliasing without derivatives: `length(dpdx(d), dpdy(d))`
      is about one physical pixel in logical units near an edge; pass the
      scale in `Globals` instead. `fwidth(d)` would be shader-only but
      softer on diagonals. Marginal.
- [ ] Glyph/path coverage (`ray_coverage`, two rays per pixel) has no
      shader-only win left: it already stops at curves behind the pixel.
      Further gains need data changes (half-precision curves, more bands
      for large paths such as map tiles, which are likely loop-bound).

## Tooling

- [x] One file per widget example: `site/examples/<name>.rs` is the site's
      code and wasm and the widget's doc example; doc tests compile it and
      the README's snippets in CI.
- [x] Golden-image tests (`tests/golden.rs`): widgets rendered offscreen
      on a virtual clock (`Bench::advance`/`settle`), animations as frame
      strips, compared against PNGs from the reference machine.
      `DFUI_BLESS=1 cargo test --test golden` rewrites them.
- [x] `tools/svg2path`: converts SVG icons, strokes included, into a compact
      asset that `Shape::from_bytes` loads, so apps needn't parse SVG at
      runtime.
- [x] `image` is a dev-dependency only: `snapshot` returns plain `Pixels`.
- [x] Integration tests of usual app patterns, driven by input events
      (`tests/patterns.rs`).
- [x] `docs/api.md`: every public item with its first doc sentence, one
      line each, written by `tools/api-index`, whose test fails when it's
      stale; for agents and people to find what exists before rewriting it.
      ponytail: reads rustfmt'd lines, not Rust, with a list of internal
      types to skip; rustdoc JSON would be exact once it's on stable.
- [ ] Fold the demo's `#[ignore]` snapshot tests into the goldens.
- [ ] Release signing config for real distribution: apps sign in CI with
      `CARGO_APK_RELEASE_KEYSTORE` from secrets (see "Release template"
      under the third app's findings).
- [ ] cargo-apk is deprecated and capped at NDK platform 35; evaluate
      xbuild or cargo-ndk + Gradle.
