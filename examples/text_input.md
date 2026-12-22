# Text input

`text_input` is a single-line field. It shows the `value` it is given and
reports each edit through `on_change`, so the text lives in your state.

Tap to focus. Arrows, Home and End move the caret by whole graphemes; with
shift they select. Ctrl/Cmd+A, C, X and V select all, copy, cut and paste.

A long press with a finger selects the word under it, and it or a right
click opens the edit menu: a bar of icons to cut, copy, paste and select all,
showing only what applies. It floats above the field, or below without
room, over everything else, so it needs no overlay of the app's.

Input methods work on Windows, macOS and Linux: a word being composed, such
as Japanese before it is chosen or an accent before its letter, shows
underlined at the caret, and the candidate window opens beside it. Password
fields keep input methods out. On Android the soft keyboard types into the
field.

In the web build a field takes typed keys only: no input method, and copy
and paste stay inside the page.
