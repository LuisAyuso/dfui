use dfui::taffy::AlignItems;
use dfui::widgets::{
    Styled, column, progress, row, slider, spinner, stacked_progress, stateful, text, wait_bar,
    wait_text,
};
use dfui::{Color, Element};

fn view() -> Element {
    stateful(|&v: &f32, h| {
        let buffered = (v * 1.6).min(1.0);
        column([
            text(format!("{:.0}%", v * 100.0)).size(18.0).into(),
            slider(v, 0.0..=1.0)
                .on_change(h.set(|ui, v| *ui = v))
                .fill_width()
                .into(),
            progress(v).fill_width().into(),
            stacked_progress([(v, Color::hex(0x3b6fe0)), (buffered, Color::hex(0xa9bdf0))])
                .fill_width()
                .into(),
            wait_bar().fill_width().into(),
            wait_text("Loading…").size(20.0).into(),
            row([spinner().into(), spinner().size(40.0).into()])
                .gap(16.0)
                .align(AlignItems::CENTER)
                .into(),
        ])
        .gap(16.0)
    })
    .padding(16.0)
    .into()
}

fn main() {
    dfui::run(view);
}
