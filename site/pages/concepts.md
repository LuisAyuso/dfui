# Concepts

## Views are functions of state

`App::view` returns a tree of elements: widgets such as `text`, `button` or
`list`, arranged with `row` and `column` and styled with `gap`, `padding`,
`grow` and the other `Styled` methods. Layout is flexbox. When state
changes, the part of the tree that reads it is built again; widgets keep
their own state (a scroll offset, an animation) by position or by key
across those rebuilds.

## Three kinds of state

- **Local UI state** that only handlers change, such as a form's fields or
  a selected tab: `stateful(|state, handle| ..)`. Handlers write it through
  `handle.with(..)` and `handle.set(..)`.
- **App state that more than handlers change**, such as data a worker
  thread loads, a timer advances or several screens share: a `Store<T>`.
  `store.update(..)` changes it from any thread and rebuilds every view made
  with `store.view(..)`.
- **Async results** fetched while a widget is shown: `future_builder`,
  `stream_builder` and `polled`, with `provide` handing them a client. They
  are cancelled when their widget leaves the tree.

## Animation

Widgets animate their own changes: a `progress` bar eases to its new
value, a `toggle` slides, overlays slide in and out, a `list` animates
inserted and moved rows by key. A frame is drawn only while something
changes or moves, so an idle app uses no CPU.

## Overlays

Dialogs, drawers, sheets and side panels float above the tree. Opened from
a handler they go through `overlays(..)`; driven by state they stay in the
tree with `.open(bool)` and slide as the value changes.

## Drawing

Everything, boxes, borders, shadows, text and icons, is drawn
analytically in one GPU shader. Text and icons come from their outlines,
so they stay sharp at any size.
