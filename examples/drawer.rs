use dfui::widgets::{Overlays, Styled, button, column, drawer, overlays, row, spacer, text};
use dfui::{Element, Handle, Role};

const WIDE: f32 = 840.0;

fn menu() -> Element {
    column(["Inbox", "Sent", "Trash"].map(|l| text(l).into()))
        .gap(16.0)
        .padding(16.0)
        .into()
}

fn page(ov: Handle<Overlays>) -> Element {
    // On a wide window the menu stays docked beside the page; on a narrow
    // one the same menu opens in a drawer.
    if dfui::window_size().0 >= WIDE {
        return row([
            column([menu()]).width(240.0).into(),
            spacer().width(1.0).bg(Role::Divider).into(),
            text("Inbox").padding(16.0).into(),
        ])
        .fill()
        .into();
    }
    column([
        button(text("Menu"))
            .on_click(move |cx| ov.show(cx, |_| drawer(menu())))
            .into(),
        text("Inbox").into(),
    ])
    .gap(16.0)
    .padding(16.0)
    .into()
}

fn view() -> Element {
    column([overlays(page).into()]).fill().into()
}

fn main() {
    dfui::run(view);
}
