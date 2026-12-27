# Writing an app on dfui

Start here when building an app on dfui rather than working on dfui itself.
This page is enough to write most apps. For a widget's exact methods, search
`docs/api.md` for its name: it is a 50 KB index, one line per item, made to
be searched rather than read through.

## An app

```rust,no_run
use dfui::widgets::{Styled, button, column, stateful, text};
use dfui::{App, Element, Theme};

struct Counter;

impl App for Counter {
    fn view(&self) -> Element {
        stateful(|n: &i32, h| {
            column([
                text(format!("Clicked {n} times")).into(),
                button(text("Click")).on_click(h.with(|n| *n += 1)).into(),
            ])
            .gap(12.0)
            .padding(16.0)
        })
        .into()
    }
    fn title(&self) -> String { "Counter".into() }
    fn size(&self) -> Option<(f32, f32)> { Some((800.0, 600.0)) }
    fn theme(&self) -> Theme { Theme::default() }
}

fn main() { dfui::run(Counter); }
```

`view` builds the tree. A plain `fn view() -> Element` works as an app too:
`dfui::run(view)`. Layout is flexbox: `row`, `column`, and `Styled` methods
(`gap`, `padding`, `grow`, `fill`, `width`, `align`, `justify`) on any widget.
`absolute()` with `inset_bottom(..)` and the other `inset_*` floats a box
over its parent, e.g. a toolbar; a wrapping `row` inside a centered parent
needs `max_fill_width()` on both, or it grows past the window instead of
wrapping. `dfui::quit()` closes the app, e.g. from an Exit button.

## State: pick one of three

| Who changes it | Use | Example |
|---|---|---|
| Only handlers in one part of the UI (a form, a toggle, a selection) | `stateful(\|s: &S, h\| ..)`; `h.with(\|s\| ..)` and `h.set(\|s, v\| ..)` make handlers | `examples/stateful.rs` |
| Anything besides a handler: worker threads, timers, a network client, or several screens | `Store<T>`: `store.view(\|m\| ..)` builds, `store.update(\|m\| ..)` changes it from any thread, `store.with` / `store.set` make handlers | `examples/store.rs` |
| One async result or a stream, fetched while a widget is shown | `future_builder`, `stream_builder`, `polled`; `provide` hands them a client | `examples/future_builder.rs` |

A whole app driven by background data is one `Store` at the root:

```rust,ignore
let store = Store::new(Model::default());
let s = store.clone();
std::thread::spawn(move || loop {
    let batch = fetch();
    s.update(|m| m.items.extend(batch));
});
dfui::run(MyApp(store)); // view: self.0.view(|m| ..)
```

A view that follows two sources, say a store and a render thread's
`Notifier`, is `watch_all(&[store.notifier(), &rendered], || ..)`: it
rebuilds when either changes.

Each `update` rebuilds the store's views; a burst of updates costs one
rebuild per frame. `stateful` state can only change from its handlers, so
don't use it for state a thread or timer writes.

A change rebuilds only the subtree of the `stateful` or `store.view` that
owns it; `App::view` runs once. So read changing data inside the closure of
its owner, not from a clone captured elsewhere, and make each `Store` once,
outside `view`. Small `stateful`s keep rebuilds small: a menu's open flag
in its own `stateful` doesn't rebuild the page around it. More on keeping an
app fast in [performance.md](performance.md#writing-a-fast-app).

State is kept by widget type and place in the tree (or `key`). A different
widget at the same place starts fresh, but the same widget type there keeps
the old state. When the arms of a `match` hold the same widget type, such as
a `stateful` per screen, return them as `OneOf2::A(..)`, `OneOf2::B(..)`
(up to `OneOf4`): each arm is then its own node with its own state.
Switching drops the screen left behind; to keep it (tabs, or a detail page
over a list that should keep its scroll), show every screen through
`offstage(hidden, child)`, which keeps a hidden child's state, tasks and
scroll offsets without laying it out, painting it or giving it input.

`.key(..)` takes any hashable value, and keys of different types never
match: a header keyed `Header` and rows keyed by a `RowId(u64)` can share a
column. Give siblings of one widget type distinct keys; debug builds warn
when two repeat.

```rust
match screen {
    Screen::List => OneOf2::A(list_screen()),
    Screen::Detail(id) => OneOf2::B(detail_screen(id)),
}
.into()
```

## Which widget

| For | Use |
|---|---|
| Text, headings | `text`, `heading` |
| Buttons | `button`, `icon_button` |
| Rows of a list: title, subtitle, icon, chevron or switch | `list_row(title).subtitle(..).leading(..).trailing(..).on_click(..)`; `button(..).list_item()` for a clickable row of your own layout |
| Text and number fields | `text_input` (`.lines(2..=5)` for several lines), `number_input`; `App::edit_menu` sets the icons and labels of their cut, copy and paste menu |
| On/off | `toggle` (acts at once), `checkbox` (an option in a form) |
| One of several | `radio`, `segmented`, `tabs`, `dropdown` |
| A value in a range | `slider` |
| Progress | `progress` (eases to new values; `.ease(d)` sets how fast), `spinner`, `wait_bar`, `wait_text("Loading…")` |
| Long lists and tables | `list` (virtualized, items `Keyed`), `table` (`.striped()`, `.highlight(i)`), `tree_view` |
| Scrolling | `scroll`; `list` scrolls by itself; `.scrollbar(Scrollbar::Always)` or `Hidden` on them, as it comes and goes by default; `revealed(i == current, row)` on each row keeps the current one in view |
| Boxes, colors, borders | `container(..).bg(..).radius(..).border(..)`, `chip`, `badge` |
| Sizes that match dfui's | `.size(TextSize::Label)`, `.radius(Rounding::Medium)`, set by `Theme::text` and `Theme::radius`; `tokens::motion`, `tokens::CONTROL_HEIGHT` |
| A raised card or panel | `.shadow(Elevation::Low)` or `Elevation::High`, set by `Theme::shadow` |
| Errors and Delete buttons | `text(..).color(Role::Danger)`, `button(..).color(Role::Danger)` |
| Faster or no animations | `motion: 0.0` in `App::theme` |
| Refresh when the app is reopened | `App::resumed` |
| Know when the window enters or leaves fullscreen | `App::fullscreen_changed`; `fullscreen()` in a view |
| Corners that differ | `.radius([12.0, 12.0, 0.0, 0.0])`, clockwise from the top left, or `Radius::top(12.0)` |
| A pulsing marker | `container(..).pulse(period)` |
| A see-through subtree, or one fading in | `opacity(a, child)`; `.ease(d)` animates changes, `.from(0.0)` fades in on first show |
| A subtree moved without relayout: following a drag, sliding in or away | `offset(dx, dy, child)`; taps follow it; `.ease(d)` animates changes, `.from(dx, dy)` slides in on first show |
| Text in a custom widget: on a baseline, along a curve, word by word | `cx.text(..)` draws it; `cx.text_engine()` gives layouts, `ascent`, `glyph_paths` and `wrap` (where each word and line landed) in the widget's fonts. Don't make a `Text::default()`: it loads the fonts again and ignores the theme |
| A photo flying from a thumbnail to the page it opens | `image(b).hero(tag)` on both; `cx.hero` in a custom widget; `overlay(..).fade_in()` around it |
| Your own typeface | `fonts: Fonts::new(REGULAR, BOLD)` in `App::theme`; `provide(Fonts::new(..), child)` for a subtree |
| Screens with a header and Back | `page`, `on_back` |
| A layout that depends on the window, e.g. two pages in landscape | `let (w, h) = dfui::window_size();` in `view`: reading it rebuilds the app on resize |
| Tabs or pages that keep their state while hidden | `column([offstage(tab != 0, a).fill().into(), offstage(tab != 1, b).fill().into()])` |
| A toolbar or panel over something tappable | `block_pointer(child)`: a tapped button keeps its tap, but a tap between buttons reaches what lies under them |
| Dialogs, menus, sheets | `dialog`, `drawer` (modal; `.width(w)`, `.right()`), `bottom_sheet`, `snackbar`, `tooltip`, `popup` |
| A detail panel beside a list | `side_panel(child, width)`, not modal, over the right edge of its parent |
| Images and icons | `image` (`.fit(Fit::Cover)`, `.anchor`, `.crop`, `.filter(Filter::Nearest)`), `icon`, the `icons` module, `svg2path` for your own |
| A drawing of your own, no input: a decoration, a sparkline | `canvas(\|cx\| ..)` with `cx.shape`, `cx.fill`, `cx.text`; `Path::outline` for curved, dashed and dotted lines, `cx.text_along` for text on a curve or at an angle; `tools/composer` draws whole layouts by hand and exports the code |
| Maps, plots, video, a Bevy HUD | the crates in `libs/`: see [lib.md](lib.md) |

Overlays opened from a handler go through `overlays(..)` and
`Handle<Overlays>::show` (`examples/overlays.rs`). An overlay that state
opens and closes stays in the tree with `.open(bool)`, and slides in and out
as the value changes.

## Animation

Most widgets animate on their own: `progress` eases, `toggle` and
`checkbox` slide, overlays slide, `list` animates inserts and moves by key.
A custom widget that takes taps keeps a `Tap` in its state and passes each
event to `tap.gesture(ev, cx)`, which returns `Gesture::Tap`, `DoubleTap`
or `LongPress`; `cx.wake_at(t)` sends it an `Event::Timer` at `t` for
timeouts of its own.

For a custom widget, keep an `Animated<T>` in its state, call
`to(target, now, duration, ease)` while painting, and `cx.request_frame()`
while `running(now)`. Nothing redraws when nothing changes, so an idle app
uses no CPU.
`cx.request_frame_at(t)`, from `paint` or from an event, paints again at
`t`, e.g. for a long press; `PaintCx::scale()` gives physical px per
logical px for bitmaps rendered to fit a box.

## Theme

`App::theme` returns the colors, read every frame, so a dark-mode switch is
`theme(store.lock().dark)`:

```rust,ignore
fn theme(&self) -> Theme {
    if self.dark { Theme::dark() } else { Theme::default() }
}
```

For your own colors, `Theme::from_colors(background, surface, ink, accent)`
works out the other roles.
`..Theme::default()` would fill them with the light defaults instead.

Widgets take roles (`Role::Accent`, `Role::Muted`, ...) or plain colors.
`docs/theming.md` has the details.

## Localization

dfui has no texts of its own (the edit menu of text fields shows icons until
`App::edit_menu` gives it labels) and takes any string, so translate with whichever
crate you like; no dfui crate is needed. [`i18n-embed`](https://docs.rs/i18n-embed)
with [`i18n-embed-fl`](https://docs.rs/i18n-embed-fl) works well: messages and
plurals in [Fluent](https://projectfluent.org) files, a compile error for an
unknown message, and the fallback language for one not yet translated.

```toml
# Cargo.toml
i18n-embed = { version = "0.16", features = ["fluent-system"] }
i18n-embed-fl = "0.10"
rust-embed = { version = "8", features = ["debug-embed"] } # embed in debug builds too, e.g. for Android
```

```toml
# i18n.toml, beside Cargo.toml
fallback_language = "en"
[fluent]
assets_dir = "i18n"
```

```text
# i18n/en/my_app.ftl: one directory per language, the file named after the crate
stops = { $n ->
    [one] { $n } stop
   *[other] { $n } stops
}
```

Keep the language in the `Store` (or `stateful`) at the root, so that
changing it rebuilds every text:

```rust,ignore
#[derive(rust_embed::RustEmbed)]
#[folder = "i18n/"]
struct Translations;

struct Model { language: usize, tr: FluentLanguageLoader } // tr: fluent_language_loader!()

impl Model {
    // Call it once at startup too.
    fn set_language(&mut self, i: usize) {
        let ids = [["en", "de"][i].parse().unwrap()];
        self.tr.load_languages(&Translations, &ids).unwrap();
        self.language = i;
    }
}

// in store.view(move |m| ..)
segmented(["English", "Deutsch"], m.language).on_change(store.set(|m, i| m.set_language(i)))
text(fl!(m.tr, "stops", n = 3))
```

- The system's language: the `sys-locale` crate.
- Numbers and dates: Fluent prints 1234.5 the same in every language; format
  them with `icu` (ICU4X) and pass the string. `number_input` takes
  `.decimal_separator(',')`, and `dfui-plot` labels take `x_format` and
  `y_format`.
- Chinese, Japanese and Thai need a `Font` with their characters, and lines
  break only at spaces.
- Arabic and Hebrew: `provide(Direction::Rtl, page)` mirrors everything below
  it: rows run from the right, text starts there, and left and right swap in
  `padding_left`, `inset_left` and the like. `provide(Direction::Ltr, ..)`
  turns a part back, e.g. a video player's controls. Mixed text is ordered by
  the Unicode bidirectional algorithm in any direction. Sliders, tabs,
  drawers and sideways scrolls turn around too, with their drags and arrow
  keys. In text fields the caret, clicks, selections and Left and Right go by
  what is seen, also where both directions meet. An icon that points along the
  text needs `.directional()`; a widget that draws its own sides asks
  `cx.direction()`.

The demo is a working example: every text in four languages, one of them
right to left, picked in its header. See `demo/src/i18n.rs`, `demo/i18n.toml`
and `demo/i18n/`.

## Testing

`Bench` drives an app without a window: taps, drags, typing and keys go
through the real runtime, on a virtual clock that moves only when the test
says so, so a long press or an animation takes no real time:

```rust,ignore
let mut b = Bench::new(MyApp::default(), (411.0, 800.0));
b.insets([24.0, 0.0, 48.0, 0.0]); // the phone's system bars
b.tap(100.0, 200.0);
b.type_text("Innsbruck");
b.key(Key::Enter);
b.drag((200.0, 600.0), (200.0, 200.0), Duration::from_millis(300));
b.settle(); // until animations, timers and `blocking` work are done
let png = b.shot(2.0); // RGBA `Pixels`, rendered on the GPU
```

`b.update(|app| ..)` changes the app between steps and `b.advance(d)` moves
the clock by `d`. Coordinates are logical px, the same as the window's.

## Not there yet

These are on the roadmap (`TODO.md`); build a stand-in if you need one:

- `drawer` without a scrim: use `side_panel`.

## When you hand-roll something

If an app needs a widget or pattern dfui lacks, add it to `TODO.md` in the
dfui repo, so it gets built once rather than in every app.
