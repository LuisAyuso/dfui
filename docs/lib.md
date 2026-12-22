# Libraries

Optional crates in `libs/`, released with dfui under one version. Each is
built only on dfui's public API, and dfui doesn't depend on any of them: an
app adds the one it needs. Their documentation is their README.

| Crate | Use it for | Docs |
| --- | --- | --- |
| `dfui-map` | Pannable, zoomable vector maps from rings and polylines the app supplies | [libs/map](../libs/map/README.md) |
| `dfui-plot` | ggplot-style plots: lines, points, bars, boxes, candles, from rows of any type | [libs/plot](../libs/plot/README.md) |
| `dfui-media` | Video from fragmented MP4 (H.264, HEVC, AAC), hardware-decoded, HDR or tone-mapped | [libs/media](../libs/media/README.md) |
| `dfui-bevy` | A dfui app as the HUD of a Bevy game, through `dfui::Embedded` | [libs/bevy](../libs/bevy/README.md) |
| `dfui-android-glue` | Runs a dfui app as an Android NativeActivity, through `dfui::platform` | [libs/android-glue](../libs/android-glue/README.md) |

Their public items are in [api.md](api.md) under each crate's name, and each
has examples in its `examples/`.
