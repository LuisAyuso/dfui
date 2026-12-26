# Number input

`number_input` is a text field for a number in a `range`. What you type
stays as typed, so a year can pass through "2" and "20" on its way to
"2026"; while the text isn't a number in range it shows red and the value
doesn't change. `on_change` gets every valid value, and Enter or leaving the
field clamps the text into range.

Keys that can't make a number in the range are ignored: letters, a minus
when the range has no negatives, and digits past what the range and
`decimals` allow. `.decimals(n)` shows the value with `n` decimals, "12.50",
and rounds what it reports; without it the value shows at most 10 decimals,
so `0.1 + 0.2` reads 0.3. `.step(x)` lets Up and Down change the value by
`x` while the field is focused.

`.decimal_separator(',')` shows and accepts a decimal comma, for languages
that write 3,5.
