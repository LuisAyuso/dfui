# dfui-composer

An experimental editor for layouts drawn by hand: decorations made of
shapes, with texts, pictures, buttons and slots on layers over and under
them. It exports a Rust module that needs only dfui. It lives in the dfui
repo and isn't published to crates.io.

```sh
cargo run --release -p dfui-composer                 # a new drawing
cargo run --release -p dfui-composer -- card.json    # made on the first save
cargo run -p dfui-composer -- --export card.json     # prints the Rust module
cargo run -p dfui-composer --example ticket          # an app using an export
```

The File menu opens and saves with the system's dialogs. Save (Ctrl+S)
writes `card.json`, the drawing, and `card.rs` beside it, the code; it won't
replace a `card.rs` that isn't its own. Keep both in the app's repo and edit
only the drawing, as each save writes the code again.

## Drawing

- Drag a part from the palette onto the page, or click it to add it in the
  middle. It goes to the layer chosen on the left.
- A selected shape shows its points as squares and a circle on each side.
  Drag a square to move the point, a circle to bend the side; bent back to
  almost straight it snaps straight.
- Double-click a side to add a point there, or a point to remove it. The
  panel on the right has the same as buttons, and exact numbers.
- **Round all** on the right rounds every corner of a shape. Select some
  points, Shift-click for more than one, and **Round selected** rounds only
  those. A rounded corner stays one point to drag; a radius too large for
  its sides is cut to what fits.
- The pen (P) adds a point per click. Click the first one to close the
  shape, Enter or Escape to stop.
- **Text along it** puts text on a shape's outline or a line, on a curve or,
  on a straight line, at an angle. **Lift** moves it off the line, **Shift**
  along it. Without fill and line only the text shows.
- Lines are solid, dashed or dotted. Colors are the theme's by name, so the
  layout follows a dark theme, or `#rrggbb`.
- Drag rows in the layer list to reorder items, move them to another layer
  or reorder layers. The eye hides a layer, also from the export; the lock keeps
  it from being picked on the page.

## Copying a design

**File → Reference image…** puts a picture (PNG, JPEG or WebP) under the
layers to draw over, as large as fits the page. With nothing selected, the
panel on the right sets its opacity, place and width, and **Fit page**
gives the page its proportions. T makes the components see-through and
back; R hides the picture. It isn't exported; the drawing keeps the path to it,
relative if the picture is in the drawing's folder.

## Keys

| Key | |
| --- | --- |
| Arrows, with Shift | Move by 1 or 10 px |
| Delete | Remove the point, or the item |
| Ctrl+Z, Ctrl+Shift+Z | Undo, redo |
| Ctrl+D | Duplicate |
| Ctrl+N, Ctrl+O | New drawing, open one |
| Ctrl+S, Ctrl+Shift+S | Save, save as |
| Ctrl+Q | Quit |
| T, R | See-through components, reference image |
| Wheel, Ctrl+wheel, 0 | Pan, zoom, fit |

## Using the code

The struct has a field for each thing the app puts in: pictures, slots, the
labels and taps of buttons, and texts marked "The app sets this text". The
rest keeps what was drawn:

```rust,ignore
mod ticket;

ticket::Ticket {
    passenger: name,
    photo: Some(bitmap),
    details: Some(column([..]).into()),
    on_check_in: Box::new(store.with(|m| m.check_in())),
    ..Default::default()
}
.view()
```

## Limits

A layout has one size, `Ticket::SIZE`, and doesn't stretch. Shapes have one
outline, so no holes. The page cuts off what sticks out of it for shapes only.
