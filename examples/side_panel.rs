use dfui::widgets::{Styled, button, column, side_panel, stateful, text};
use dfui::{Element, Role};

fn view() -> Element {
    stateful(|open: &bool, h| {
        column([
            text("Hosts").size(20.0).into(),
            button(text(if *open {
                "Hide details"
            } else {
                "Show details"
            }))
            .on_click(h.with(|open| *open = !*open))
            .into(),
            side_panel(
                column([
                    text("host-7").size(20.0).into(),
                    text("eu-west, online").color(Role::Muted).into(),
                    button(text("Close"))
                        .on_click(h.with(|open| *open = false))
                        .into(),
                ])
                .gap(12.0),
                280.0,
            )
            .open(*open)
            .into(),
        ])
        .gap(16.0)
        .padding(16.0)
        .fill()
    })
    .fill()
    .into()
}

fn main() {
    dfui::run(view);
}
