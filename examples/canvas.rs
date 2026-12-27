use dfui::path::Stroke;
use dfui::widgets::{Styled, canvas, container, text};
use dfui::{Element, Path, Rect, Role, Shape};

fn view() -> Element {
    // A ticket: two curves bend its sides in. Made once, not on every paint.
    let edge = [
        [[8.0, 8.0], [120.0, 8.0], [232.0, 8.0]],
        [[232.0, 8.0], [200.0, 54.0], [232.0, 100.0]],
        [[232.0, 100.0], [120.0, 100.0], [8.0, 100.0]],
        [[8.0, 100.0], [40.0, 54.0], [8.0, 8.0]],
    ];
    let view = Rect::new(0.0, 0.0, 240.0, 108.0);
    let fill = Shape::new(
        Path {
            contours: vec![edge.to_vec()],
        },
        view,
    );
    let dots = Shape::new(Path::outline(&edge, Stroke::round(3.0), &[0.0, 7.0]), view);
    let ticket = canvas(move |cx| {
        cx.shape(&fill, cx.rect, cx.color(Role::Selected));
        cx.shape(&dots, cx.rect, cx.color(Role::Accent));
    });
    container(ticket.absolute().inset(0.0))
        .child(
            text("Admit one")
                .absolute()
                .inset_left(80.0)
                .inset_top(42.0),
        )
        .width(240.0)
        .height(108.0)
        .into()
}

fn main() {
    dfui::run(view);
}
