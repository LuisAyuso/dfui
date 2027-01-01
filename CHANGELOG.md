# Changelog

What changed in each release, breaking changes first. Releases before 0.4
are summarized loosely; `git log v0.3.1..v0.3.2` and similar have the rest.

## 0.7.0 (2027-01-01)

### Breaking

- `dfui_media::Codec` has an `Av1` variant: a `match` on it needs an arm
  for it.

### Added

- dfui-media plays AV1 with AAC sound, decoded on the CPU by dav1d through
  libavcodec, 10-bit HDR included. `codecs()` lists `av1` where the CPU has
  eight threads or more and dav1d decodes a small test clip.
- `dfui_media::Stats::frame_rate`: the video's frames per second, from the
  first timestamps in the stream, so an app can match the display's rate
  before much is shown.

### Fixed

- Video at 24 fps on a 60 Hz screen keeps an even 3:2 rhythm: frames are
  picked by a clock locked to the display's refreshes, where jitter in the
  sound clock and in paint times broke the rhythm, visible in pans.
- 10-bit frames decoded on the CPU reach the GPU faster: their copy into
  16-bit planes writes into buffers sized up front, where it grew them
  sample by sample.

## 0.6.2 (2027-01-01)

### Added

- `dfui_media::Player::stats()`: what a player has done so far, for a stats
  overlay: the codec, size, bit depth and transfer it decodes, whether the GPU
  decodes it (and without a copy), bytes read, frames decoded, shown and
  dropped as late, decode time, and frames and seconds of sound queued.

## 0.6.1 (2027-01-01)

### Fixed

- Animations and video stay on vsync: a frame a widget asks for is
  presented even when nothing on screen changed, where it waited on a timer
  that drifted against the display. Video at 24 fps on a 60 Hz screen no
  longer holds a frame for four refreshes every couple of seconds.

## 0.6.0 (2026-12-28)

### Breaking

- `absolute()` places a box by its parent, as documented. It went by the
  nearest parent that was absolute itself or had a popup, often the window.
- Padding and `min_height` on a `number_input` are its field's, as on a
  `text_input`, so it can be made smaller; they went around the field. Put it
  in a `container` for space around it.
- A character key pressed with Ctrl (Cmd on macOS) arrives as the new
  `Key::Command`, not as `Key::Char`, so Ctrl+Z is no longer taken for a Z:
  match `Key::Command('z')` where a handler relied on it.
- `Handle<Overlays>::confirm` takes the label of its Cancel button after
  `ok`, so apps can translate it: write
  `ov.confirm(cx, title, body, "Delete", "Cancel", on_ok)`.
- A text field whose value the app changes keeps its caret with the text
  around it, e.g. when typing is turned to upper case; it went to the end. It
  still does for a text with nothing in common.
- `text_input` drops line breaks typed or pasted into it, unless it has
  `.lines(..)`.
- `Bench` has a clipboard of its own, empty at first, not the system's;
  `Bench::copy` fills it.
- `text` breaks words longer than its line, e.g. a URL, where they stuck out.
  In a row short of space it shrinks to 10 times its font size rather than to
  such a word. `.max_lines(1)` cuts it with "…" instead.
- Scrollers go a little past their ends and spring back, for a finger, a
  fling and the wheel. `Theme::motion` 0 turns the springing off.
- A scrollbar shows over the edge of every scroller while it moves, and a
  mouse press on the last 12 px there takes the scrollbar, not the content
  under it. `.scrollbar(Scrollbar::Hidden)` brings the old look back.

### Added

- `canvas(|cx| ..)`: a box a closure paints, for decorations and small
  drawings that don't need a widget of their own.
- `PaintCx::text_along`: text along a curve or at an angle, sharp and as fast
  to draw as upright text. `path::length` helps to centre it.
- Dashed and dotted lines: `path::dash` cuts a line by a pattern, and
  `Path::outline` draws one along curves, solid or dashed, open or closed.
  `path::flatten` gives a curve's points.
- `Key::Command`: a character key pressed with Ctrl (Cmd on macOS), e.g. to undo or
  save; it reaches `on_key` while a text field is focused too.
- An experimental layout editor in the repo, `tools/composer`: draw shapes,
  place components on layers, trace a design over a reference image, and
  export the layout as Rust that needs only dfui. It isn't published to
  crates.io; run it with `cargo run --release -p dfui-composer`.
- Scrollbars on `scroll`, `list`, `table` and text fields of several lines: a
  track with a thumb as long as the part in view, for the mouse to drag. They
  slide in while used and out when left alone; `.scrollbar(Scrollbar::Always)`
  keeps one in a strip beside the content, `Scrollbar::Hidden` removes it.
- `App::fullscreen_changed`: the window became fullscreen or left it, also
  through the window manager.
- `Bench::hover` moves a mouse, as opposed to a finger.
- `text_input(..).lines(2..=5)`: a field that wraps, takes line breaks and
  grows with its text, then scrolls, by a finger too. It asks for `Keyboard::Multiline`.
- `Event::ComposeCaret`: where an input method has its caret in the text it is
  composing; text fields show it there, and shade the part being worked on.
- Three dots stand in for paste in the edit menu while the clipboard has no
  text. A backend's `Host::has_clipboard_text` can answer without reading it.
- `App::edit_menu` sets what the edit menu of text fields shows: icons (yours
  or the new `icons::cut`, `copy`, `paste` and `select_all`), text or both per
  action, in a bar or a column.
- `number_input(..).decimal_separator(',')` for languages with a decimal
  comma.
- `fullscreen()`: whether the window is fullscreen now, also when the window
  manager changed it.
- A Localization section in `docs/apps.md`, and the demo in English, German,
  Spanish and Arabic, switched in its header.
- Experimental right-to-left interfaces: `provide(Direction::Rtl, page)`
  mirrors layout, widgets and their input below it, and mixed text is ordered
  by the Unicode bidirectional algorithm, text fields and their caret
  included. `Icon::directional` and
  `Shape::mirrored` turn arrows around; `direction()` on `PaintCx`, `EventCx`
  and `Text` tells a widget which way it reads.

### Other

- A window is laid out again when its display's scale changes, also on
  platforms that don't follow that with a resize.
- A list flung to its end no longer rests a little past it when its last rows
  are shorter than the others.
- Text starting with a space wraps after it when the first word doesn't fit,
  and words of mixed direction keep to the line where they are cut.

## 0.5.0 (2026-12-22)

### Breaking

- Android support moved to the `dfui-android-glue` crate. Add it under
  `[target.'cfg(target_os = "android")'.dependencies]` and write
  `dfui_android_glue::run(app, android)` for `dfui::run_android`,
  `dfui_android_glue::AndroidApp` for `dfui::AndroidApp` and
  `dfui_android_glue::with_activity` (and `::jni`) for
  `dfui::android::with_activity`. dfui no longer depends on `jni`.

- `Theme` has new fields: `danger`, `on_danger`, `fonts`, `text`, `radius`,
  `shadow` and `motion`. A theme that lists every field needs
  `..Theme::default()`, or `..Theme::from_colors(..)` if it is dark, for a
  red that reads on it.
- `Focus::radius` is a `Rounding`: write `8.0.into()` for `8.0`.
- `radius` and `size` setters and the methods of `PaintCx` and `Text` that
  take a radius or a text size take `impl Into<..>`: a number of another
  type, such as an `f64`, or a bare `x.into()` no longer compiles there.
- Buttons, toggles, sliders and segmented controls share one shadow,
  `Shadows::low`, so theirs change slightly.
- dfui's widgets draw their sizes and corners from the theme, whose defaults
  are `tokens::text` and `tokens::radius`.
- `spinner` is a filled shape morphing between a circle, a triangle and a
  pentagon instead of a spiral. Its size and color setters are the same.
- A pressed label that wraps stays regular instead of turning bold.
- `number_input` clamps a draft out of range when the field is left, not only
  on Enter, and shows one in the theme's `danger`.
- `number_input` ignores keys that can't make a number in its range
  (letters, a minus with no negatives, digits past the range's or
  `decimals`' length) and shows at most 10 decimals, so float noise like
  `0.30000000000000004` reads 0.3. Use `text_input` for free text.
- A `tabs` bar's least width is one tab, not all its labels, since it now
  shortens and scrolls: in a `row` it can shrink. Give it `.fill_width()`
  or a `width` to keep it wide.
- `dfui::snapshot` is gone. Use `Bench`: `let mut b = Bench::new(app,
  (w, h))` in logical px, `b.advance(Duration::from_secs(2))`, then
  `b.shot(scale)`; `b.key(..)` and `b.tap(..)` before the shot replace
  driving the app by hand.
- `drawer(..)` returns a `Drawer`, which takes `modal`, `on_dismiss` and
  `open` like an `Overlay`. `Handle<Overlays>::show` takes either; where an
  `Overlay` is needed by type, e.g. a function returning one, add `.into()`.
- `table(..)` returns a `Table` instead of a `Stateful<TableSort>`; its
  layout modifiers are the same. Only code that names the type changes.
- `Handle<Overlays>::confirm` draws its `ok` button in `danger`. For a
  question that destroys nothing, show a `dialog` of your own.

### Added

- Input methods on Windows, macOS and Linux: a text field turns the IME on
  while focused, opens its candidate window at the caret and shows a word
  being composed underlined, as `Event::Compose`. Password fields keep it
  off. `Host::set_ime_area` passes the caret to a backend.
- Copy and paste on Android use the system clipboard, so text moves
  between a dfui app and others. A backend brings its own through
  `Host::has_clipboard`, `get_clipboard` and `set_clipboard`.
- An edit menu for text fields: a finger's long press selects the word
  and, like a right click, opens a bar of icons to cut, copy, paste and select all,
  drawn over everything on desktop and Android alike. Right clicks reach
  widgets as `Event::ContextMenu`.
- `image(..)` takes `fit(Fit::Contain | Cover | Width | Height)`,
  `anchor(x, y)`, `crop(rect)` and `filter(Filter::Nearest)`; a crop doesn't
  bleed in the pixels around it. `PaintCx::image_region` and `Fit::place` do
  the same for a custom widget.
- `dfui::platform`: `Driver` and the `Host` trait, for a backend that runs
  dfui from its own event loop and window. `dfui-android-glue` is one.
- `Embedded` on Android, for a dfui view in a surface the app owns (an
  input method, say).
- `Embedded::update` and `Embedded::next_frame`: a host can draw only when
  the frame changed and sleep until the next is due.
- `Theme::fonts`: the typeface behind `Font::DEFAULT` and `Font::BOLD`, for
  the whole app or, with `provide(Fonts::new(..), child)`, a subtree.
- `Theme::danger` and `on_danger`, with `Role::Danger` and `OnDanger`: a red
  for errors and for buttons that delete. `Theme::from_colors` picks one that
  reads on its grounds.
- `Theme::text` and `Theme::radius`: the text sizes and corner radii of
  dfui's widgets, for the app or, with `provide`, a subtree. Name one with
  `.size(TextSize::Label)` and `.radius(Rounding::Medium)`.
- A line height per text size: `body: (16.0, 24.0).into()` in `TextSizes`; a
  single number keeps the font's own.
- `PaintCx` and `Text` methods take a `TextSize` where they took px, so a
  custom widget follows the theme's sizes and line heights.
- `Theme::motion`: how long animations take, 0 for none. Every `Animated`
  value follows it.
- `App::resumed`: the window is on screen again after being hidden, on
  Android, the web, macOS and X11.
- `Radius`: a radius per corner, `.radius([12.0, 12.0, 0.0, 0.0])` or
  `Radius::top(12.0)`, on boxes, buttons, images and shadows.
- `Theme::shadow`: the shadows of dfui's widgets, used as
  `.shadow(Elevation::Low)` or `Elevation::High`.
- `Font::ITALIC` and `Font::BOLD_ITALIC`, slanted from the upright fonts
  unless the theme has its own.
- `image(..).hero(tag)` and `PaintCx::hero`: a picture two widgets share
  flies between them, e.g. from a thumbnail to the photo it opens and back.
- `App::fullscreen` is followed as it changes, so an app can switch between
  fullscreen and a window while it runs.
- `Overlay::fade_in` for overlays that don't slide.
- `Event::Blur` and `TextInput::on_blur`: the focus left the widget.
- `wait_text`: a line like "Loading…" with a bold wave running through it.
- `offset(dx, dy, child)`: draws a subtree moved, taps included, without
  relayout, e.g. following a drag; `.ease(d)` and `.from(dx, dy)` animate
  it like `opacity`. `(f32, f32)` is `Lerp`, so `Animated` takes a point.
- `PaintCx::text_engine`: the `Text` a widget paints with, in its theme's
  fonts, and `Text::ascent`, where the baseline sits below a line's top.
- `Text::wrap`: where `layout` puts each word and line, at exact positions,
  to highlight, hit-test or animate words.
- `tabs` short of room cut the other tabs' labels with "…", keeping the
  selected one whole, and scroll sideways past that, instead of clipping.
  The demo uses `tabs` at every width.
- `Bench` is public and documented, a test driver for apps: `tap`,
  `drag`, `type_text`, `key` and `insets` on top of `event`, `advance`,
  `settle` and `shot`; a long press works under `advance`.
- `list_row(title)`: a list row with `subtitle`, `leading`, `trailing` and
  `on_click`, its text cut to one line so the trailing part stays on screen.
- `Drawer::width(w)` and `Drawer::right()` for a narrower or wider drawer
  along either edge; its example docks the same content in a `row` on wide
  windows.
- `Table::striped` shades every other row and `Table::highlight(index)`
  marks one item wherever sorting puts it.
- `NumberInput::decimals(n)` shows and rounds to `n` decimals, and
  `NumberInput::step(x)` lets Up and Down change the value by `x`.

### Other

- Shadows on Mali GPUs (Pixel phones) no longer show a dark bar under the
  bottom-right corner of every box.
- `segmented`'s indicator rounds only on the track's ends and is flat on
  a side facing another option, easing between the two as it slides.
- A dropdown's menu keeps its whole soft shadow while it unrolls, instead
  of a cut-off one that pops in at the end, and on closing its shadow slides
  away with it rather than lingering under the field; it fades in with the
  slide, so the edge it unrolls from doesn't cut it visibly. Sliding overlays
  travel their shadow's reach further.
- A `Bitmap`'s pixels leave RAM once it is drawn: images no longer take
  their size twice. The GPU device is kept across an Android suspend, so
  they don't need re-uploading, and `gpu()` stays the same device.
- A bitmap larger than the GPU's texture limit is drawn downscaled instead
  of not at all.

## 0.4.2 (2026-12-20)

### Performance

- A sorted `table` re-sorts its last order on a rebuild, which costs one
  pass while it still holds: 2.6 → 1.4 ms at 100 000 rows.
- Finding widgets by position in the tree no longer scans siblings, which
  wide parents paid on every layout: resizing 1000 cards 7.5 → 4.3 ms.
- Rows and pages that leave the tree keep their layout for a while, so a
  search that hides rows and brings them back, or a switch back to a page,
  skips measuring them again: hiding and showing 1000 cards 12.4 → 1.4 ms.
- Layout no longer allocates per node to compare children, so a rebuild
  of 1000 cards is about 10% cheaper.
- Words over 64 bytes, such as URLs, are shaped without caching, so the
  word cache stays bounded in bytes.

### Other

- Kept layout nodes cost memory: up to the largest tree's node count is
  held beside the live one.
- `docs/performance.md` holds only current numbers, gui-bench's included.

## 0.4.1 (2026-12-20)

### Added

- `Theme::dark()`: a dark theme beside the light default.
- `watch_all(&[&a, &b], build)`: a `watch` that rebuilds when any of
  several notifiers fires; `Store::notifier` lets a store be one of them.
- `window_size()`: the window's size while building; a view that reads it
  rebuilds when the window is resized.
- `icon(..).rotate(deg)` and `Shape::rotated`: any direction for an arrow,
  not only the ones drawn as icons.
- `Dropdown::width(w)`: a fixed width so dropdowns in a form line up.
- `opacity(alpha, child)`: draws a subtree see-through; `.ease(d)` animates
  changes and `.from(a)` fades it in when first shown.
- `revealed(on, child)`: the enclosing `scroll` glides a marked child into
  view, e.g. the current row, without computing its offset.
- `.aspect(ratio)` on any widget: a height that follows the width.
- `Tap` and `Gesture` for custom widgets: `tap.gesture(ev, cx)` reports
  taps, double taps and long presses.
- `EventCx::wake_at(t)` and `Event::Timer`: a widget's own timeouts.

### Fixed

- `Bench::settle` runs tasks a `Notifier` woke before it returns.

## 0.4.0 (2026-12-20)

### Breaking

- **A different widget type at the same place starts with fresh state.**
  A node's id now includes its widget type, so its state, running task and
  focus no longer pass to whatever widget replaces it. Code that relied on
  that sharing, such as swapping a `future_builder` for a `stream_builder`
  in place, gets a fresh node.
- **`Element::key` takes any `K: Hash + 'static`** and keys of different
  types never match. `.key(x.into())` no longer infers its type: write the
  type, as in `.key(u64::from(x))`. An untyped literal such as `.key(3)` is
  an `i32` key, which doesn't match a `3u64` elsewhere.
- **Siblings with the same widget type and key each get their own state**,
  by their order among the repeats; they used to share one. Debug builds
  warn once. The same goes for repeated keys in a `list` model, whose rows
  used to share heights, the scroll anchor and animations.
- **Keys, text and Back skip hidden subtrees**: `offstage` children and list
  rows sliding out get no input of any kind, and focus leaves a node once
  it is hidden. Only pointer events skipped them before.
- **`snapshot()` runs the app for two seconds on a virtual clock** before
  rendering, so builders resolve and animations rest; it used to render
  the first frame. `Bench` polls new tasks after each rebuild, so
  `Bench::settle` now runs sources and their timers to the end, and waits
  in real time for `blocking` work the app started.
- **A tapped button, icon button, toggle, checkbox or radio keeps the tap**
  from widgets under it that aren't its ancestors: a toolbar button over a
  tappable page no longer taps the page too. A `scroll` around a button
  still sees the press, so drags that start on buttons still scroll.
- **A touch that had two fingers doesn't tap.** Unless a widget captured
  it (a pinch, a pan), it ends with `Event::Cancel` instead of
  `PointerUp`.
- `list` slides in a single new row only; several arriving in one rebuild
  appear in place.
- The focus ring takes the accent of the theme its widget is drawn in
  (`provide`), not the app's.
- A re-sorted `table` starts from the top instead of keeping the first
  visible row in place.

### Added

- `Theme::from_colors(background, surface, ink, accent)`: works out the
  other roles, so a dark theme no longer keeps light menus, tracks and
  outlines from `..Theme::default()`.
- `OneOf2`..`OneOf4`: arms of a `match` that hold the same widget type each
  keep their own state.
- `snackbar_action(message, label, on_click)`: a snackbar with an
  Undo-style text button.
- `offstage(hidden, child)`: keeps a hidden child's state, tasks and scroll
  offsets without laying it out, painting it or giving it input, for tabs
  that keep their pages and a page over a list.

### Other

- A label that fit at its measured width no longer wraps when painted a
  fraction of a pixel narrower and runs past its box.
- Dev builds keep line tables only (`debug = "line-tables-only"`, none for
  dependencies), which cut the target directory by more than 10×.

## 0.3.2 (2026-12-19)

- A builder's task is dropped when another widget takes its place.

## 0.3.1 (2026-12-19)

- `block_pointer`, `dfui::quit()`, `PaintCx::scale()`, `absolute`/`inset`
  and `max_width` modifiers, the Linux app id (`App::app_id`).
- Text input placeholders drawn in `muted`.

## 0.3.0 (2026-12-14)

- Partial rebuilds: a state change rebuilds only its owner's subtree, and
  layout only the rebuilt ranges.
- `Store`, `side_panel`, `checkbox`, `Handle::with`/`Handle::set`, optional
  children (`Option` into `Element`), `Placer`, `Button::list_item`,
  per-side padding, design tokens and a design-rules audit.
- `docs/apps.md` as the guide for app authors, `docs/api.md` generated.
- Optional crates moved to `libs/`; `dfui-plot` gained a time axis and gaps.

## 0.2.0 (2026-11-25)

- `dfui-media` (hardware video, HDR10), horizontal scrolling, keyboard
  focus and navigation, pinch gestures, screen and backdrop layers.
- `dfui-map` released with dfui.

## 0.1.0 (2026-11-20)

First release.
