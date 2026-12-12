use dfui::Element;
use dfui::widgets::{Styled, column, segmented, stateful, text};

const RANGES: [&str; 3] = ["Day", "Week", "Month"];

fn view() -> Element {
    stateful(|&selected: &usize, h| {
        column([
            segmented(RANGES, selected)
                .on_change(h.set(|ui, v| *ui = v))
                .into(),
            text(format!("Showing one {}", RANGES[selected].to_lowercase()))
                .size(18.0)
                .into(),
        ])
        .gap(12.0)
    })
    .padding(16.0)
    .into()
}

fn main() {
    dfui::run(view);
}
