use dfui::widgets::{Styled, column, radio, stateful, text};
use dfui::{Color, Element};

const SIZES: [&str; 3] = ["Small", "Medium", "Large"];

fn view() -> Element {
    stateful(|&picked: &usize, h| {
        column(SIZES.into_iter().enumerate().map(|(i, label)| {
            radio(picked == i, text(label))
                .accent(Color::hex(0x3b6fe0))
                .on_select(h.with(move |ui| *ui = i))
                .into()
        }))
        .gap(4.0)
    })
    .padding(16.0)
    .into()
}

fn main() {
    dfui::run(view);
}
