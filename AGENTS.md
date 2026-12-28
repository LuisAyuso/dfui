# Working on dfui

Building an app on dfui rather than changing dfui? Read `docs/apps.md`
instead of this file: it covers the app, state, widgets, animation and
theming in a few pages. Search `docs/api.md` for exact signatures; don't
read it whole.

Start with `README.md` for the commands, `docs/architecture.md` for how it fits
together, and `TODO.md` for the roadmap. Tick off or add items in `TODO.md` as
part of a change.

Before writing a helper, a layout workaround or a widget, look it up in
`docs/api.md`: every public function, method and type, one line each; search
it rather than reading it through. Apps on dfui live in their own repos
and start from `docs/apps.md`.

## Layout

- `src/` — the framework crate (`dfui`)
- `demo/` — demo app, desktop binary and Android `cdylib`
- `libs/` — optional crates on dfui's public API, released with it:
  - `libs/map/` — vector map widget (`dfui-map`)
  - `libs/media/` — hardware-decoded video (`dfui-media`)
  - `libs/plot/` — ggplot-style plots (`dfui-plot`)
  - `libs/bevy/` — dfui as a Bevy game's HUD (`dfui-bevy`), on `dfui::Embedded`
  - `libs/android-glue/` — the Android backend (`dfui-android-glue`), on `dfui::platform`
- `site/` — docs site published to GitHub Pages: guide pages and a live example per widget
- `tools/api-index/` — writes `docs/api.md` from the sources
- `tools/composer/` — experimental layout editor: draw shapes and components on layers, export Rust
- `tools/svg2path/` — converts SVG icons to shapes an app can bundle (see Icons in `README.md`)
- `docs/apps.md` — the guide for app authors: start here to build on dfui
- `docs/api.md` — generated index of the public API, one line per item
- `docs/architecture.md` — how it fits together
- `docs/rendering.md` — renderer details and design decisions
- `docs/glyphs.md` — how text and icons are drawn from outlines (Slug)
- `docs/tree.md` — the flattened node list and its id cache
- `docs/async-and-state.md` — study: external/async state and the web port
- `docs/state-management.md` — study: state architectures across UI frameworks
- `docs/data-models.md` — list and tree models, virtualized lists, tables and trees
- `docs/theming.md` — the `Theme`, color roles and how other frameworks do it
- `docs/design-rules.md` — study: measurable design rules from Material, Fluent, HIG and WCAG, checked against dfui
- `docs/lib.md` — the crates in `libs/` and what each is for; each one's docs are its README
- `docs/hdr.md` — HDR10 output of a dfui window
- `docs/icons.md`, `docs/android.md`, `docs/web.md` — icons, and the Android and web builds
- `docs/development.md` — running the demo, tests and benches
- `docs/performance.md` — measured numbers, optimizations done, and how to write a fast app
- `TODO.md` — roadmap and current performance baseline
- `CHANGELOG.md` — what each release changed, breaking changes first

## Checks

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
```

Golden images in `tests/golden/` are compared against PNGs from the reference
machine. On a mismatch, the actual image and a diff land in `target/golden/`.
Look at them first; rewrite the goldens with
`DFUI_BLESS=1 cargo test --test golden` only for an intended visual change.
Tests marked `#[ignore]` need a GPU: `cargo test -- --include-ignored`.

## Conventions

- Keep comments to a minimum: only a non-obvious why, never past behavior.
  Docstrings are one short paragraph.
- When the public API or its docs change, run `cargo run -p api-index`; its
  test fails while `docs/api.md` is out of date. When an app hand-rolls
  something dfui has, fix the docs where it was missed, not only `TODO.md`.
- A `ponytail:` comment marks a deliberate shortcut and its ceiling.
- Commit directly to `main`. Title up to 50 characters saying what changed;
  a short body saying why.
- New widgets get an example in `examples/` (`<name>.rs` code, `<name>.md`
  page text), added to `WIDGETS` in `site/src/main.rs` and to the widget's docs
  with `#[doc = example!("<name>")]`, and a golden when they draw something new.

## Releases

- The tag is annotated and its message becomes the GitHub release's notes:
  the version's `CHANGELOG.md` section.
- Before a release (the version bump and tag), update `CHANGELOG.md`: turn
  "Unreleased" into the version and date, and check it against
  `git log <last tag>..HEAD`.
- List what breaks compatibility first, under "Breaking": API changes,
  and behavior changes an app could rely on (state, input, layout, timing).
  Say what to write instead. Then what was added, then the rest, briefly.
- Note a breaking change under "Unreleased" in the same commit that makes
  it, so the release only has to check the list.
