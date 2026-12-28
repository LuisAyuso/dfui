# Development

Running the demo, the tests and the benchmarks from a checkout.

```sh
cargo run -p dfui-demo --release   # desktop
cargo test                         # GPU tests: cargo test -- --include-ignored
cargo test --test patterns         # usual app patterns, driven by input events
cargo bench --bench cpu            # criterion CPU frame benches
cargo bench --bench gpu            # criterion GPU benches (timestamp-measured)
scripts/android-bench.sh gpu       # same benches on the connected phone (or cpu)
```

`scripts/android-bench.sh` needs the Android setup in [android.md](android.md).

## Property tests

Some tests run on random input: `src/runtime/stress.rs` (trees and edits, see
`docs/tree.md`), wrapping in `src/text.rs`, carets in `src/caret.rs` and
scrolling in `src/runtime/scrollbar_tests.rs`. 256 cases run by default, more
with `PROPTEST_CASES=20000 cargo test -p dfui --lib caret`. A failure is
shrunk and saved in `proptest-regressions/`; commit that file with the fix.

## Golden images

`tests/golden.rs` renders widgets offscreen on a virtual clock and compares
them with the PNGs in `tests/golden/`, which come from the reference machine
(CI leaves them out for that reason). After an intended change:

```sh
DFUI_BLESS=1 cargo test --test golden
```

## Debugging switches

- `DFUI_SHOW_DAMAGE=1` tints the area redrawn each frame.
- `DFUI_SHOW_COST=1` shows what each pixel costs: red counts the curves the
  glyph shader tested, green the instances drawn there (see
  [rendering.md](rendering.md)).
- `RUST_LOG=dfui=info` logs frame stats (`fps … cpu … gpu …`) every 2 s.

## README media

The pictures in `site/media/` are rendered offscreen on a virtual clock, then
encoded with ffmpeg:

```sh
cargo run -p dfui-demo --release --example widgets -- --shot site/media/widgets.png
cargo run -p dfui-demo --release --example font_morph -- --frames /tmp/morph
cargo run -p dfui-map --release --example osm -- --zoom /tmp/zoom
ffmpeg -framerate 30 -i /tmp/morph/%04d.png -vf "split[a][b];[a]palettegen=max_colors=64[p];[b][p]paletteuse=dither=none" site/media/font-morph.gif
ffmpeg -framerate 30 -i /tmp/zoom/%04d.ppm -vf "fps=20,split[a][b];[a]palettegen=max_colors=32[p];[b][p]paletteuse=dither=none" site/media/amsterdam-zoom.gif
```

`font_morph` takes the second font as an argument (Liberation Serif Italic
by default). `scripts/site.sh` copies `site/media/` into the site.

## Releasing

dfui, dfui-map, dfui-media, dfui-bevy, dfui-plot and dfui-android-glue share one version
(`[workspace.package]` in `Cargo.toml`, and the `dfui` line under
`[workspace.dependencies]`). A `v*` tag that matches it runs the tests,
publishes them all and makes a GitHub release
(`.github/workflows/release.yml`). The release notes are the tag's message,
so make an annotated tag: `git tag -a v0.6.0`, with the version's
`CHANGELOG.md` section as its message.
