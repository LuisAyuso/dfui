use std::time::Duration;

use dfui::widgets::{Styled, button, column, offset, row, stateful, text};
use dfui::{Color, Element};

fn view() -> Element {
    stateful(|&aside: &bool, h| {
        let card = column([
            text("Today").size(20.0).into(),
            text("Meeting at 10:00").into(),
        ])
        .gap(6.0)
        .padding(16.0)
        .bg(Color::hex(0xe8eefc))
        .radius(12.0);
        column([
            row([button(text(if aside { "Back" } else { "Move aside" }))
                .on_click(h.with(|a| *a = !*a))
                .into()])
            .into(),
            // Slides in from below when first shown, then eases sideways.
            offset(if aside { 160.0 } else { 0.0 }, 0.0, card)
                .from(0.0, 200.0)
                .ease(Duration::from_millis(300))
                .into(),
            text("Layout doesn't move: this line stays under the card's place.").into(),
        ])
        .gap(12.0)
        .padding(16.0)
    })
    .into()
}

fn main() {
    dfui::run(view);
}
