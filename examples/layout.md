# Row, column, container

Layout is flexbox. `row` and `column` place children along an axis,
`container` wraps a single child, and `spacer().grow(1.0)` takes up the
leftover room.

The `Styled` modifiers set padding, gap, size, grow and shrink, alignment
and wrapping. Containers also draw a background, rounded corners, a border
and a soft shadow, all as distance fields. `radius` takes one number, four
(clockwise from the top left), or a step of the theme such as
`Rounding::Medium`.
