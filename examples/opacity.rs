use std::time::Duration;

use dfui::widgets::{Styled, button, column, opacity, row, stateful, text};
use dfui::{Color, Element};

fn view() -> Element {
    stateful(|&dim: &bool, h| {
        let card = column([
            text("Today").size(20.0).into(),
            text("Meeting at 10:00").into(),
            text("Lunch at 13:00").into(),
        ])
        .gap(6.0)
        .padding(16.0)
        .bg(Color::hex(0xe8eefc))
        .radius(12.0);
        column([
            row([button(text(if dim { "Show" } else { "Dim" }))
                .on_click(h.with(|d| *d = !*d))
                .into()])
            .into(),
            // Fades in when first shown, then eases between the two levels.
            opacity(if dim { 0.3 } else { 1.0 }, card)
                .from(0.0)
                .ease(Duration::from_millis(400))
                .into(),
        ])
        .gap(12.0)
        .padding(16.0)
    })
    .into()
}

fn main() {
    dfui::run(view);
}
