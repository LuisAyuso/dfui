# Canvas

`canvas` is a box that a closure paints: decorations, a sparkline, a dashed
frame. The closure gets the `PaintCx` a custom widget would, with the box in
`cx.rect`. It has no size of its own and takes no input.

`Path::outline` draws a line along curves, solid or dashed. A pattern of
`[6.0, 4.0]` is dashes of 6 px with gaps of 4 px; a dash of 0 with round ends
is a dot. Around a closed shape the pattern stretches to fit without a seam.

`cx.text_along` sets text along a line, on a curve from `path::flatten` or, on
a straight line, at an angle.
