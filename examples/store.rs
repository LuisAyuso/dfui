use dfui::widgets::{Styled, button, column, row, text};
use dfui::{Element, Store};

#[derive(Default)]
struct Model {
    received: u32,
    paused: bool,
}

thread_local! {
    // A worker thread would hold a clone and call `update` the same way.
    static STORE: Store<Model> = Store::new(Model::default());
}

fn view() -> Element {
    let store = STORE.with(Store::clone);
    let s = store.clone();
    store
        .view(move |m| {
            let status = if m.paused { "paused" } else { "receiving" };
            column([
                text(format!("Received {}, {status}", m.received)).into(),
                row([
                    button(text("Receive"))
                        .on_click(s.with(|m| m.received += 1))
                        .into(),
                    button(text(if m.paused { "Resume" } else { "Pause" }))
                        .on_click(s.with(|m| m.paused = !m.paused))
                        .into(),
                ])
                .gap(8.0)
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
