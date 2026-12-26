# Scroll

`scroll` clips its child to its own box and scrolls it vertically: wheel,
or drag with a fling that slows down after release. Give it a bounded
height (`grow` inside a column, or `height`) so there is something to
scroll.

`.horizontal()` scrolls sideways instead, like the shelf of cards at the
top: drag, a sideways touchpad swipe, or shift+wheel. A plain wheel over it
still scrolls the page. Its items need `.shrink(0.0)`, or the row squeezes
them into the box. `.reveal(span)` glides to keep a span in view when it
changes, e.g. the item with keyboard focus.

A scrollbar slides in at the edge while the content moves or the mouse is
near, and slides out again when left alone. Its thumb is as long as the part
in view is of the whole; drag it with the mouse, or press the track to go
there. `.scrollbar(Scrollbar::Always)` keeps it in a strip of its own beside
the content, and `Scrollbar::Hidden` does without. `list` and `table` have the
same; so does a text field of several lines.

At an end the content goes a little further and springs back.
