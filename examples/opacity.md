# Opacity

`opacity(alpha, child)` draws a whole subtree see-through, from 0
(invisible) to 1. `.ease(d)` animates changes, and `.from(a)` starts there
when the child first appears, so `opacity(1.0, page).from(0.0).ease(d)`
fades a page in.

Only the drawing changes: the child keeps its space and its input. Hide it
with `offstage` instead. Overlapping parts fade one by one, so they show
through each other.
