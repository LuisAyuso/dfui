use dfui::Element;
use dfui::widgets::{Styled, column, number_input, stateful_with, text};

fn view() -> Element {
    stateful_with(
        || (2026.0, 12.5),
        |&(year, price): &(f64, f64), h| {
            column([
                number_input(year)
                    .range(1990.0..=2100.0)
                    .on_change(h.set(|ui, v| ui.0 = v))
                    .into(),
                text(format!("Starts in {year}")).size(18.0).into(),
                // Two decimals; Up and Down change it by 0.50.
                number_input(price)
                    .range(0.0..=1000.0)
                    .decimals(2)
                    .step(0.5)
                    .on_change(h.set(|ui, v| ui.1 = v))
                    .into(),
                text(format!("Costs {price:.2}")).size(18.0).into(),
            ])
            .gap(12.0)
        },
    )
    .padding(16.0)
    .into()
}

fn main() {
    dfui::run(view);
}
