# Hero

`image(bitmap).hero(tag)` shares a picture between widgets, such as a
thumbnail and the photo it opens. One of them shows it at a time, the last to
appear; when it moves to another it flies there, over everything else, and
back when that one goes. Give each picture its own `tag`.

A custom widget calls `cx.hero(tag, rect, |cx, flight| ..)` and draws in
`flight.rect`. What it paints after that, and its children, lie on the
picture and fade in as it lands.

`Overlay::fade_in` fades the rest of an overlay in around the flight.
