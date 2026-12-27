//! An app around a layout drawn in the composer. `ticket.json` is the
//! drawing and `ticket.rs` the exported code:
//! `cargo run -p dfui-composer -- tools/composer/examples/ticket/ticket.json`

use dfui::taffy::{AlignItems, JustifyContent};
use dfui::widgets::{Styled, column, row, stateful, text};
use dfui::{Element, Role};

mod ticket;
use ticket::Ticket;

fn view() -> Element {
    stateful(|&done: &bool, h| {
        let detail = |name: &str, value: &str| {
            row([
                text(name).color(Role::Muted).grow(1.0).into(),
                text(value).into(),
            ])
            .into()
        };
        let ticket = Ticket {
            passenger: "Grace Hopper".into(),
            to: "JFK".into(),
            details: Some(column([detail("Gate", "F 12"), detail("Seat", "4A")]).into()),
            check_in: if done { "Checked in" } else { "Check in" }.into(),
            on_check_in: Box::new(h.with(|done| *done = !*done)),
            ..Ticket::default()
        };
        column([ticket.into()])
            .fill()
            .align(AlignItems::CENTER)
            .justify(JustifyContent::CENTER)
    })
    .fill()
    .into()
}

fn main() {
    dfui::run(view);
}
