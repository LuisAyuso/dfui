# Table

`table(model, columns)` shows a model's items as rows, on top of a
virtualized `list`. `Column::new(title, cell)` describes one column;
`width` fixes it, otherwise columns share the space left. With `sort_by`,
tapping the header sorts by it, then reversed, then back to the model's order.

`.striped()` shades every other row, for long rows of numbers, and
`.highlight(index)` marks the model's item at `index` in the theme's
`selected` color wherever sorting puts it, e.g. the current month of a
payment schedule.
