# Offset

`offset(dx, dy, child)` draws a subtree moved by `dx`, `dy` logical px, and
taps land where it is drawn. Layout doesn't change: the child keeps its
space and its neighbors stay put, so the offset can change every frame,
e.g. to follow a drag.

`.ease(d)` animates changes instead of jumping, and `.from(dx, dy)` starts
there when the child first appears, so `offset(0.0, 0.0, sheet).from(0.0,
300.0).ease(d)` slides a sheet up. The moved child isn't clipped to its box.
