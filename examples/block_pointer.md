# Block pointer

A pointer event goes to every widget under the pointer, topmost first, until
one stops it. A tapped button keeps its tap from what lies under it, but a
tap on a toolbar's padding or between its buttons goes on to what's under
the toolbar. `block_pointer(child)` stops pointer events in its box once its
children have had them.

Here the page turns when tapped, but not when a toolbar button is.
