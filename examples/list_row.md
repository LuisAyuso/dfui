# List row

`list_row(title)` is one row of a list: a title, with `.subtitle(..)` for a
smaller, muted second line, `.leading(..)` for an icon or avatar before it
and `.trailing(..)` for a chevron, switch or time after it. Title and
subtitle keep to one line each and end in "…" when cut, so the trailing part
stays on screen. With `.on_click(..)` the whole row is tappable and shows a
press highlight. Rows are at least 56 px tall, 72 with a subtitle; put them
in a `list` or a `column`.
