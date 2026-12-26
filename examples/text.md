# Text

`text` draws a run of text straight from glyph outlines, so it stays sharp
at any size and zoom. It wraps at spaces to the width it is given, and
inside words longer than that, e.g. a URL; `.max_lines(1)` ends in "…" instead.

Set `size` in logical pixels or by a name of the theme's, such as
`TextSize::Label`, `color`, and `font` with any TrueType or
OpenType bytes; characters a font lacks fall back to the bundled DejaVu Sans.
`Font::BOLD`, `Font::ITALIC` and `Font::BOLD_ITALIC` name the theme's fonts.
Set your own typeface in `Theme::fonts`, or for part of the page with
`provide(Fonts::new(regular, bold), child)`.
