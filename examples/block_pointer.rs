use dfui::taffy::{AlignItems, JustifyContent};
use dfui::widgets::{Styled, block_pointer, button, column, container, row, stateful, text};
use dfui::{Color, Element};

fn view() -> Element {
    stateful(|&(page, taps): &(u32, u32), h| {
        // The whole area turns the page on a tap, as a reader does.
        let reader = button(
            column([
                text(format!("Page {page}")).size(28.0).into(),
                text(format!("{taps} taps on the page")).into(),
            ])
            .gap(8.0)
            .align(AlignItems::CENTER),
        )
        .color(Color::hex(0xe8e9ee))
        .flat()
        .on_click(h.with(|s| {
            s.0 += 1;
            s.1 += 1;
        }))
        .fill();
        // Without block_pointer, "Back" would also turn the page: the tap
        // reaches the reader under the toolbar too.
        let toolbar = block_pointer(
            row([
                button(text("Back").color(Color::WHITE))
                    .on_click(h.with(|s| s.0 = s.0.saturating_sub(1)))
                    .into(),
                button(text("Start").color(Color::WHITE))
                    .on_click(h.with(|s| s.0 = 0))
                    .into(),
            ])
            .gap(8.0)
            .padding(10.0)
            .bg(Color::WHITE)
            .radius(12.0),
        );
        column([
            reader.into(),
            container(toolbar)
                .absolute()
                .inset_left(0.0)
                .inset_right(0.0)
                .inset_bottom(16.0)
                .justify(JustifyContent::CENTER)
                .into(),
        ])
        .fill()
    })
    .into()
}

fn main() {
    dfui::run(view);
}
