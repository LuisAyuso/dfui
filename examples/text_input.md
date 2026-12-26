# Text input

`text_input` is a text field. It shows the `value` it is given and reports
each edit through `on_change`, so the text lives in your state. If you
change the text on the way, e.g. to upper case, the caret stays in place.

A field has one line unless you give it `.lines(2..=5)`: then it wraps,
starts two lines tall, grows with the text to five and scrolls past that.
Enter starts a new line. With `on_submit`, Enter submits instead and
Shift+Enter starts the line, as in a chat; Return on Android's soft keyboard
always starts a line.

Tap to focus. Arrows, Home and End move the caret by whole graphemes, Up,
Down and the page keys by lines; with shift they select. Ctrl/Cmd+A, C, X and V select all, copy, cut and paste.

A long press with a finger selects the word under it, and it or a right
click opens the edit menu: a bar of icons to cut, copy, paste and select all,
showing only what applies. It floats above the field, or below without
room, over everything else, so it needs no overlay of the app's. Three dots
stand in for paste while the clipboard has no text.

Input methods work on Windows, macOS and Linux: a word being composed, such
as Japanese before it is chosen or an accent before its letter, shows
underlined at the caret, with the part the input method is working on
shaded, and the candidate window opens beside it. Password
fields keep input methods out. On Android the soft keyboard types into the
field.

In the web build a field takes typed keys only: no input method, and copy
and paste stay inside the page.
