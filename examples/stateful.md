# Stateful

`stateful` keeps local state `S` (any `Default` type) across rebuilds,
matched by tree position or `Element::key`. Its build closure gets the
state and a `Copy` handle; `h.with(|ui| ..)` and `h.set(|ui, v| ..)` make
handlers that change it, and the subtree is rebuilt from the new state.
`stateful_with(init, build)` starts from a value instead, and its `S`
needn't be `Default`.

In a list of entries that can be removed, key each row by an id stored in
the entry (`Element::from(row).key(entry.id)`), given when the entry is
made. Keyed by position, removing a row would hand its state to the next.

Each card below owns its own `open` flag.
