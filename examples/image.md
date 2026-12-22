# Image

`image(bitmap)` draws decoded pixels, stretched over its box. Sized on one
axis it keeps its aspect ratio; `radius` rounds it and `tint` multiplies
every pixel.

In a box of another shape, `fit` picks how it fills it: `Fit::Contain`
letterboxes, `Fit::Cover` crops, `Fit::Width` and `Fit::Height` match one
side. `anchor(x, y)` places it, so a cover can keep the top of a photo.
`crop` shows only part of the bitmap, such as a sprite from a sheet, and
`filter(Filter::Nearest)` keeps pixels sharp when scaled up.

dfui doesn't decode files: build a `Bitmap` from RGBA8 with a crate such as
`image`, on any thread. Keep it and clone it, since each new `Bitmap` is a
new texture.
