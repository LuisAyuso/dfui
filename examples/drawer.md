# Drawer

`drawer(child)` is a modal, full-height panel sliding in along the left
edge, 280 px wide. Show it through an `overlays` host, like a `dialog`.
`.width(w)` sets the panel's width and `.right()` puts it along the right
edge, e.g. for filters.

On a wide window, keep the same content docked beside the page instead: read
`window_size()` while building and put it in a `row`, as here. Narrow the
window below 840 px and the menu moves into a drawer behind a button.
