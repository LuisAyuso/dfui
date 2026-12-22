use dfui::taffy::{AlignItems, JustifyContent};
use dfui::widgets::{Styled, column, container, list_row, stateful, text, toggle};
use dfui::{Element, Role};

fn avatar(initial: &str) -> Element {
    container(text(initial).color(Role::OnAccent))
        .bg(Role::Accent)
        .radius(20.0)
        .width(40.0)
        .height(40.0)
        .align(AlignItems::CENTER)
        .justify(JustifyContent::CENTER)
        .into()
}

fn view() -> Element {
    stateful(|&(opened, wifi): &(u32, bool), h| {
        column([
            list_row("Anna Berger")
                .subtitle("See you at the station at eight, the train leaves at quarter past")
                .leading(avatar("A"))
                .trailing(text("09:41").color(Role::Muted))
                .on_click(h.with(|ui| ui.0 += 1))
                .into(),
            list_row("Wi-Fi")
                .trailing(toggle(wifi).on_change(h.set(|ui, on| ui.1 = on)))
                .into(),
            list_row(format!("Opened {opened} times"))
                .trailing(text("›").color(Role::Muted))
                .on_click(h.with(|ui| ui.0 += 1))
                .into(),
        ])
    })
    .into()
}

fn main() {
    dfui::run(view);
}
