# Block pointer

A pointer event goes to every widget under the pointer, topmost first, until
one stops it, and buttons don't stop it. So a toolbar floating over something
tappable passes each tap on to what's under it. `block_pointer(child)` stops
pointer events in its box once its children have had them.

Here the page turns when tapped, but not when a toolbar button is.
