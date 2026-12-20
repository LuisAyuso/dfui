//! A form of everyday widgets: `cargo run -p dfui-demo --release --example widgets`,
//! or `-- --shot out.png` for the README's picture.

use dfui::taffy::AlignItems;
use dfui::widgets::{
    Styled, button, checkbox, column, container, heading, radio, row, segmented, slider, spacer,
    stateful_with, text, text_input, toggle,
};
use dfui::{Bench, Color, Element, Role, Shadow};

const SIZES: [&str; 3] = ["Small", "Medium", "Large"];

struct Order {
    name: String,
    delivery: usize,
    size: usize,
    gift: bool,
    notify: bool,
    quantity: f32,
}

fn view() -> Element {
    let init = || Order {
        name: "Ada Lovelace".into(),
        delivery: 1,
        size: 1,
        gift: true,
        notify: true,
        quantity: 3.0,
    };
    let form = stateful_with(init, |o: &Order, h| {
        let radios = SIZES.into_iter().enumerate().map(|(i, s)| {
            radio(o.size == i, text(s))
                .on_select(h.with(move |o| o.size = i))
                .into()
        });
        column([
            heading("New order").into(),
            text_input(o.name.clone())
                .placeholder("Name")
                .on_change(h.set(|o, v| o.name = v))
                .into(),
            segmented(["Pickup", "Delivery"], o.delivery)
                .on_change(h.set(|o, i| o.delivery = i))
                .into(),
            row(radios).gap(16.0).into(),
            row([
                checkbox(o.gift).on_change(h.set(|o, v| o.gift = v)).into(),
                text("Gift wrap").into(),
                spacer().grow(1.0).into(),
                text("Notify me").into(),
                toggle(o.notify)
                    .on_change(h.set(|o, v| o.notify = v))
                    .into(),
            ])
            .gap(8.0)
            .align(AlignItems::CENTER)
            .into(),
            text(format!("Quantity {:.0}", o.quantity)).into(),
            slider(o.quantity, 1.0..=10.0)
                .on_change(h.set(|o, v: f32| o.quantity = v.round()))
                .into(),
            row([
                spacer().grow(1.0).into(),
                button(text("Cancel")).color(Role::Track).flat().into(),
                button(text("Place order")).into(),
            ])
            .gap(12.0)
            .into(),
        ])
        .gap(16.0)
    });
    container(form)
        .bg(Role::Surface)
        .radius(16.0)
        .shadow(Shadow {
            color: Color::BLACK.alpha(0.12),
            offset: (0.0, 4.0),
            blur: 16.0,
        })
        .padding(24.0)
        .width(420.0)
        .into()
}

fn app() -> Element {
    container(view()).padding(24.0).into()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, file] = &args[..]
        && flag == "--shot"
    {
        let p = Bench::new(app, (468.0, 470.0)).shot(2.0);
        image::save_buffer(file, &p.rgba, p.width, p.height, image::ColorType::Rgba8).unwrap();
        return;
    }
    dfui::run(app);
}
