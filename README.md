# dfui

[![crates.io](https://img.shields.io/crates/v/dfui.svg)](https://crates.io/crates/dfui)
[![docs.rs](https://img.shields.io/docsrs/dfui)](https://docs.rs/dfui)
[![tests](https://github.com/LuisAyuso/dfui/actions/workflows/test.yml/badge.svg)](https://github.com/LuisAyuso/dfui/actions/workflows/test.yml)
[![lint](https://github.com/LuisAyuso/dfui/actions/workflows/lint.yml/badge.svg)](https://github.com/LuisAyuso/dfui/actions/workflows/lint.yml)
[![examples](https://img.shields.io/badge/examples-live-blue)](https://luisayuso.github.io/dfui/)
[![rust](https://img.shields.io/badge/rust-1.90%2B-orange.svg)](https://www.rust-lang.org)
[![license](https://img.shields.io/crates/l/dfui.svg)](https://github.com/LuisAyuso/dfui/blob/main/LICENSE)

A declarative UI framework for Rust with an analytic renderer. Every pixel
is computed from exact geometry in one wgpu shader: boxes, borders and
shadows from signed distances, and text and icons from their Bézier
outlines with the
[Slug algorithm](https://github.com/LuisAyuso/dfui/blob/main/docs/glyphs.md).
There is no glyph atlas, no tessellation and no MSAA, so:

- **Sharp at any size.** A 12px and a 400px letter share the same few KB
  of curves; zoom, DPI and animated scale never blur or re-rasterize.
- **Glyphs are geometry.** Outlines can be morphed and masked like any
  shape: a label turns bold glyph by glyph, an icon turns into another.
- **Exact antialiasing** from the per-pixel rate of the distance, not from
  samples.
- **Cheap to redraw.** The scene is a flat list of instances, diffed per
  node; a frame shades only the damaged pixels, and an unchanged frame
  isn't drawn at all.

<p align="center">
  <img src="https://raw.githubusercontent.com/LuisAyuso/dfui/main/site/media/amsterdam-zoom.gif" alt="A vector map of central Amsterdam zooming from the whole city into the letters of the Damrak street name" width="640"><br>
  <em>Central Amsterdam with <a href="https://github.com/LuisAyuso/dfui/tree/main/libs/map">dfui-map</a>,
  from the whole city down to 25 px per metre: the street name stays sharp.
  Map data © OpenStreetMap contributors.</em>
</p>

The same code runs on the desktop and on Android. The web isn't a main
goal, but it is supported as long as that needs no architectural changes;
it is what runs the docs site's live examples, on WebGPU.

```rust,no_run
use dfui::widgets::{button, stateful, text};
use dfui::{App, Element};

struct Counter;

impl App for Counter {
    fn view(&self) -> Element {
        stateful(|n: &i32, h| {
            button(text(format!("+ {n}"))).on_click(h.with(|ui| *ui += 1))
        })
        .into()
    }
}

fn main() { dfui::run(Counter); }
```

The [examples page](https://luisayuso.github.io/dfui/) runs every widget live
in the browser.

## What it is

- **Views as functions of state.** `App::view` builds a tree of elements;
  `stateful` keeps a widget's state across rebuilds, and `watch` with a
  `Notifier` rebuilds when worker threads change the data a view reads.
- **Flexbox layout** through [Taffy](https://github.com/DioxusLabs/taffy).
- **A full widget library**, themed through color roles; see below.
- **Desktop and Android** from one codebase: winit on the desktop; a
  NativeActivity on Vulkan on Android, with edge-to-edge drawing, the back
  button and the soft keyboard. HDR10 output where the screen takes it.
- **Text for any language:** input methods, an edit menu, text fields of
  several lines, mixed-direction text, and right-to-left layouts that mirror
  widgets and their input (experimental). See Localization in
  [Writing an app](https://github.com/LuisAyuso/dfui/blob/main/docs/apps.md).
- **Your own drawing:** a `canvas` paints paths, dashed or dotted lines, and
  text along a curve or at an angle, as sharp as the widgets.
- **Small:** no SVG parser or image codecs in the framework.
  [`svg2path`](https://github.com/LuisAyuso/dfui/tree/main/tools/svg2path) turns SVG icons into shapes at
  build time, and apps decode their own images.
- **Tested by rendering:** an off-screen `Bench` drives apps with events on a
  virtual clock, and golden images pin how each widget draws.

## Performance

Drawing text and shapes analytically from their curves costs less than it
sounds: dfui redraws only the pixels that changed, rebuilds only the part of
the view whose state changed, and lays out only that part.

[gui-bench](https://github.com/zortax/gui-bench) drives the same dashboard
(metric cards, a chart, filters and an orders table) in twelve Rust GUI
frameworks under a headless compositor, and times each interaction from
input to the frame on screen. Typical response, the median of ten hovers,
clicks, keys and page switches, lower is better:

| Rows in the table | dfui | zgui | iced (tuned) | egui | freya |
| --- | --- | --- | --- | --- | --- |
| 300 | **7.3 ms** | 9.0 ms | 10.5 ms | 11.5 ms | 11.2 ms |
| 1,000 | **11.1 ms** | 13.2 ms | 20.1 ms | 21.0 ms | 22.4 ms |
| 3,000 | **22.7 ms** | 28.4 ms | 54.9 ms | 50.3 ms | over 1 s |

With 3,000 rows dfui keeps the live dashboard at 135 fps and a fling at
142 fps on a 144 Hz screen, and uses the least CPU of the twelve while
idle (level with zgui at 3,000 rows). Where it still trails is resizing
big screens, which lays out every node again. The full results, the
benches behind them and tips for a fast app are in
[performance.md](https://github.com/LuisAyuso/dfui/blob/main/docs/performance.md).

## Widgets

<p align="center">
  <img src="https://raw.githubusercontent.com/LuisAyuso/dfui/main/site/media/widgets.png" alt="A form with a text field, a segmented button, radio buttons, a checkbox, a toggle, a slider and two buttons" width="468"><br>
  <em>Everyday widgets in the default theme
  (<a href="https://github.com/LuisAyuso/dfui/blob/main/demo/examples/widgets.rs">widgets</a>).</em>
</p>

Ready to use and themed through color roles:

- **Input:** [buttons](https://luisayuso.github.io/dfui/widgets/button.html), [text](https://luisayuso.github.io/dfui/widgets/text_input.html) and
  [number](https://luisayuso.github.io/dfui/widgets/number_input.html) fields, [checkboxes](https://luisayuso.github.io/dfui/widgets/checkbox.html),
  [radios](https://luisayuso.github.io/dfui/widgets/radio.html), [toggles](https://luisayuso.github.io/dfui/widgets/toggle.html), [sliders](https://luisayuso.github.io/dfui/widgets/slider.html),
  [segmented buttons](https://luisayuso.github.io/dfui/widgets/segmented.html), [tabs](https://luisayuso.github.io/dfui/widgets/tabs.html),
  [dropdowns](https://luisayuso.github.io/dfui/widgets/dropdown.html) and [chips](https://luisayuso.github.io/dfui/widgets/chip.html).
- **Data:** virtualized [lists](https://luisayuso.github.io/dfui/widgets/list.html), sortable [tables](https://luisayuso.github.io/dfui/widgets/table.html)
  and [trees](https://luisayuso.github.io/dfui/widgets/tree_view.html), with scrollbars and a bounce at the ends.
- **Navigation and overlays:** [pages](https://luisayuso.github.io/dfui/widgets/page.html) with back navigation,
  [dialogs](https://luisayuso.github.io/dfui/widgets/dialog.html), [drawers](https://luisayuso.github.io/dfui/widgets/drawer.html),
  [bottom sheets](https://luisayuso.github.io/dfui/widgets/bottom_sheet.html), [snackbars](https://luisayuso.github.io/dfui/widgets/snackbar.html) and
  [tooltips](https://luisayuso.github.io/dfui/widgets/tooltip.html).
- **Display:** [text](https://luisayuso.github.io/dfui/widgets/text.html), [icons](https://luisayuso.github.io/dfui/widgets/icon.html), [images](https://luisayuso.github.io/dfui/widgets/image.html),
  [progress bars and spinners](https://luisayuso.github.io/dfui/widgets/progress.html), and a
  [canvas](https://luisayuso.github.io/dfui/widgets/canvas.html) to paint on.

Every one has a [live example](https://luisayuso.github.io/dfui/) in the
browser, with its code.

## Crates

| Crate | |
|---|---|
| [dfui](https://crates.io/crates/dfui) | The framework. |
| [dfui-map](https://github.com/LuisAyuso/dfui/tree/main/libs/map) | Pannable, zoomable vector maps. |
| [dfui-media](https://github.com/LuisAyuso/dfui/tree/main/libs/media) | Hardware-decoded video (VA-API, MediaCodec), HDR. |
| [dfui-plot](https://github.com/LuisAyuso/dfui/tree/main/libs/plot) | ggplot-style plots: lines, bars, boxes, candles. |
| [dfui-bevy](https://github.com/LuisAyuso/dfui/tree/main/libs/bevy) | A dfui app as the HUD of a Bevy game. |
| [dfui-android-glue](https://github.com/LuisAyuso/dfui/tree/main/libs/android-glue) | Runs a dfui app on Android. |

The five in `libs/` are built only on dfui's public API, and dfui doesn't
depend on them. All six release together under one version.

## Tools

In the repo, not published to crates.io:

- [svg2path](https://github.com/LuisAyuso/dfui/tree/main/tools/svg2path)
  turns SVG icons, strokes included, into shapes an app bundles.
- [composer](https://github.com/LuisAyuso/dfui/tree/main/tools/composer), an
  experimental layout editor: draw shapes, put components on layers over a
  reference image, and export a Rust module that needs only dfui.
- [api-index](https://github.com/LuisAyuso/dfui/tree/main/tools/api-index)
  writes the [API index](https://github.com/LuisAyuso/dfui/blob/main/docs/api.md)
  from the sources.

## Apps built with it

- [meteo](https://github.com/LuisAyuso/meteo): daily and hourly weather for
  Spain (AEMET) and Austria (GeoSphere) on a map of their regions.
- [busapp](https://github.com/LuisAyuso/busapp): Innsbruck's buses on a map,
  with trip planning.
- [comics](https://github.com/LuisAyuso/comics): a fullscreen comic reader
  for Linux tablets (PDF, EPUB, CBZ, CBR), one page in portrait and two in
  landscape.

## Status

dfui is young and below 1.0: a minor version (0.2 → 0.3) may break the API,
a patch version doesn't. Most of the code is written with coding agents;
[`AGENTS.md`](https://github.com/LuisAyuso/dfui/blob/main/AGENTS.md) and the generated
[API index](https://github.com/LuisAyuso/dfui/blob/main/docs/api.md), every public item on one line, are
kept for them.

## Documentation

- [Writing an app](https://github.com/LuisAyuso/dfui/blob/main/docs/apps.md):
  the app, state, widgets, animation and theming on a few pages; start
  here, and point coding agents here.
- [Examples and guides](https://luisayuso.github.io/dfui/): getting started,
  concepts, and a live page per widget.
- [API reference](https://docs.rs/dfui) and the
  [API index](https://github.com/LuisAyuso/dfui/blob/main/docs/api.md).
- Design: [architecture](https://github.com/LuisAyuso/dfui/blob/main/docs/architecture.md),
  [rendering](https://github.com/LuisAyuso/dfui/blob/main/docs/rendering.md),
  [glyphs](https://github.com/LuisAyuso/dfui/blob/main/docs/glyphs.md),
  [state management](https://github.com/LuisAyuso/dfui/blob/main/docs/state-management.md),
  [theming](https://github.com/LuisAyuso/dfui/blob/main/docs/theming.md), [HDR](https://github.com/LuisAyuso/dfui/blob/main/docs/hdr.md).
- [Libraries](https://github.com/LuisAyuso/dfui/blob/main/docs/lib.md): maps, plots, video and Bevy,
  each documented in its own README.
- [Icons](https://github.com/LuisAyuso/dfui/blob/main/docs/icons.md): converting SVGs with `svg2path`.
- [Development](https://github.com/LuisAyuso/dfui/blob/main/docs/development.md): the demo, tests, benches,
  releasing.
- [Performance](https://github.com/LuisAyuso/dfui/blob/main/docs/performance.md): measured numbers,
  what has been optimized, and how to keep an app fast.
- [Android](https://github.com/LuisAyuso/dfui/blob/main/docs/android.md) and
  [Web](https://github.com/LuisAyuso/dfui/blob/main/docs/web.md) builds; the web build serves the
  docs site's live examples.

## License

[MIT](https://github.com/LuisAyuso/dfui/blob/main/LICENSE). The bundled fonts `assets/DejaVuSans*.ttf` keep
their own license, the DejaVu Fonts License derived from Bitstream Vera:
[`assets/DejaVuSans-LICENSE.txt`](https://github.com/LuisAyuso/dfui/blob/main/assets/DejaVuSans-LICENSE.txt).
The edit menu's icons in `assets/icons/` come from [Lucide](https://lucide.dev), under
the ISC license: [`assets/icons/LUCIDE-LICENSE.txt`](https://github.com/LuisAyuso/dfui/blob/main/assets/icons/LUCIDE-LICENSE.txt).
