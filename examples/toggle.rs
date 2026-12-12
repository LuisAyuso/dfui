use dfui::taffy::AlignItems;
use dfui::widgets::{Styled, row, stateful, text, toggle};
use dfui::{Color, Element};

fn view() -> Element {
    stateful(|&on: &bool, h| {
        row([
            toggle(on)
                .accent(Color::hex(0x4cae6e))
                .on_change(h.set(|ui, v| *ui = v))
                .into(),
            text(if on { "Wi-Fi on" } else { "Wi-Fi off" })
                .size(18.0)
                .into(),
        ])
        .gap(12.0)
        .align(AlignItems::CENTER)
    })
    .padding(16.0)
    .into()
}

fn main() {
    dfui::run(view);
}
