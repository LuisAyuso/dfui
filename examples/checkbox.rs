use dfui::Element;
use dfui::taffy::AlignItems;
use dfui::widgets::{Styled, checkbox, column, row, stateful, text};

#[derive(Default)]
struct Filters {
    online: bool,
    alerts: bool,
}

fn option(label: &str, on: bool, f: impl Fn(&mut dfui::EventCx, bool) + 'static) -> Element {
    row([checkbox(on).on_change(f).into(), text(label).into()])
        .gap(10.0)
        .align(AlignItems::CENTER)
        .into()
}

fn view() -> Element {
    stateful(|f: &Filters, h| {
        column([
            option("Online hosts", f.online, h.set(|f, v| f.online = v)),
            option("Hosts with alerts", f.alerts, h.set(|f, v| f.alerts = v)),
        ])
        .gap(12.0)
    })
    .padding(16.0)
    .into()
}

fn main() {
    dfui::run(view);
}
