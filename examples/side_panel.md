# Side panel

`side_panel(child, width)` slides a full-height panel over the right edge
of its parent, such as a list's detail view. It isn't modal: the rest of
the page stays usable. `.open(bool)` slides it in and out, so whatever
holds the state can drive it, a handler or a `Store` a worker updates.
