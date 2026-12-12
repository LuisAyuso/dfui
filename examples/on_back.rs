use dfui::Element;
use dfui::widgets::{Styled, button, column, on_back, stateful, text};

fn view() -> Element {
    stateful(|&inner: &bool, h| -> Element {
        if inner {
            column([
                on_back(h.with(|ui| *ui = false)).into(),
                text("Details. Press Escape to go back.").into(),
            ])
            .into()
        } else {
            button(text("Open details"))
                .on_click(h.with(|ui| *ui = true))
                .into()
        }
    })
    .padding(16.0)
    .into()
}

fn main() {
    dfui::run(view);
}
