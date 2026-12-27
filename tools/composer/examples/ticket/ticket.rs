//! Ticket, drawn in dfui-composer. Change it there and export it again.

use dfui::path::{Point, Quad, Stroke, flatten, length};
use dfui::taffy::AlignItems;
use dfui::widgets::{Styled, button, canvas, column, container, image, spacer, text};
use dfui::{Bitmap, Color, Element, EventCx, Fit, Font, PaintCx, Path, Rect, Role, Shape};

const BODY: [Quad; 12] = [
    [[28.0, 12.0], [180.0, 12.0], [332.0, 12.0]],
    [[332.0, 12.0], [348.0, 12.0], [348.0, 28.0]],
    [[348.0, 28.0], [348.0, 155.0], [348.0, 282.0]],
    [[348.0, 282.0], [318.0, 300.0], [348.0, 318.0]],
    [[348.0, 318.0], [348.0, 385.0], [348.0, 452.0]],
    [[348.0, 452.0], [348.0, 468.0], [332.0, 468.0]],
    [[332.0, 468.0], [180.0, 468.0], [28.0, 468.0]],
    [[28.0, 468.0], [12.0, 468.0], [12.0, 452.0]],
    [[12.0, 452.0], [12.0, 385.0], [12.0, 318.0]],
    [[12.0, 318.0], [42.0, 300.0], [12.0, 282.0]],
    [[12.0, 282.0], [12.0, 155.0], [12.0, 28.0]],
    [[12.0, 28.0], [12.0, 12.0], [28.0, 12.0]],
];
const WAVE: [Quad; 7] = [
    [[28.0, 12.0], [180.0, 12.0], [332.0, 12.0]],
    [[332.0, 12.0], [348.0, 12.0], [348.0, 28.0]],
    [[348.0, 28.0], [348.0, 74.0], [348.0, 120.0]],
    [[348.0, 120.0], [250.0, 176.0], [180.0, 132.0]],
    [[180.0, 132.0], [100.0, 84.0], [12.0, 146.0]],
    [[12.0, 146.0], [12.0, 87.0], [12.0, 28.0]],
    [[12.0, 28.0], [12.0, 12.0], [28.0, 12.0]],
];
const WAVE_EDGE: [Quad; 2] = [
    [[12.0, 154.0], [100.0, 92.0], [180.0, 140.0]],
    [[180.0, 140.0], [250.0, 184.0], [348.0, 128.0]],
];
const STAR: [Quad; 10] = [
    [[312.0, 29.0], [313.46, 32.5], [314.91, 36.0]],
    [[314.91, 36.0], [318.69, 36.3], [322.46, 36.6]],
    [[322.46, 36.6], [319.59, 39.06], [316.71, 41.53]],
    [[316.71, 41.53], [317.59, 45.22], [318.47, 48.9]],
    [[318.47, 48.9], [315.23, 46.93], [312.0, 44.95]],
    [[312.0, 44.95], [308.77, 46.93], [305.53, 48.9]],
    [[305.53, 48.9], [306.41, 45.22], [307.29, 41.53]],
    [[307.29, 41.53], [304.42, 39.06], [301.54, 36.6]],
    [[301.54, 36.6], [305.32, 36.3], [309.09, 36.0]],
    [[309.09, 36.0], [310.54, 32.5], [312.0, 29.0]],
];
const PERFORATION: [Quad; 1] = [[[38.0, 300.0], [180.0, 300.0], [322.0, 300.0]]];
const ARC: [Quad; 1] = [[[96.0, 206.0], [180.0, 150.0], [264.0, 206.0]]];
const STOPS: [Quad; 1] = [[[92.0, 206.0], [180.0, 206.0], [268.0, 206.0]]];

/// The layout, with what the app puts into it.
pub struct Ticket {
    /// The text along "Arc".
    pub arc_text: String,
    /// The text "Passenger".
    pub passenger: String,
    /// The text "From".
    pub from: String,
    /// The text "To".
    pub to: String,
    /// The picture "Photo", cropped to its box; a plain box without.
    pub photo: Option<Bitmap>,
    /// What goes into the slot "Details".
    pub details: Option<Element>,
    /// The label of the button "Check in".
    pub check_in: String,
    /// Runs when "Check in" is tapped.
    pub on_check_in: Box<dyn Fn(&mut EventCx)>,
}

impl Default for Ticket {
    fn default() -> Self {
        Ticket {
            arc_text: "11 h 25 min".into(),
            passenger: "Anna Berger".into(),
            from: "VIE".into(),
            to: "HND".into(),
            photo: None,
            details: None,
            check_in: "Check in".into(),
            on_check_in: Box::new(|_| {}),
        }
    }
}

impl Ticket {
    /// Width and height, logical px.
    pub const SIZE: (f32, f32) = (360.0, 480.0);

    pub fn view(self) -> Element {
        column([
            // Paper
            {
                let body = area(&BODY);
                let body_line = shape(Path::outline(&BODY, Stroke::round(1.5), &[]));
                let wave = area(&WAVE);
                let wave_edge_line = shape(Path::outline(&WAVE_EDGE, Stroke::round(3.0), &[]));
                let star = area(&STAR);
                let perforation_line =
                    shape(Path::outline(&PERFORATION, Stroke::round(3.0), &[0.0, 9.0]));
                canvas(move |cx| {
                    cx.shape(&body, cx.rect, cx.color(Role::Surface));
                    cx.shape(&body_line, cx.rect, cx.color(Role::Divider));
                    cx.shape(&wave, cx.rect, cx.color(Role::Accent));
                    cx.shape(&wave_edge_line, cx.rect, cx.color(Role::Accent).alpha(0.4));
                    cx.shape(&star, cx.rect, cx.color(Role::OnAccent).alpha(0.8));
                    cx.shape(&perforation_line, cx.rect, cx.color(Role::Outline));
                })
                .absolute()
                .inset(0.0)
                .into()
            },
            // Route
            {
                let arc_line = shape(Path::outline(&ARC, Stroke::round(2.0), &[7.0, 5.0]));
                let arc_path = flatten(&ARC);
                let arc_text = self.arc_text;
                let stops_line = shape(Path::outline(&STOPS, Stroke::round(9.0), &[0.0, 176.0]));
                canvas(move |cx| {
                    cx.shape(&arc_line, cx.rect, cx.color(Role::Accent));
                    let color = cx.color(Role::Muted);
                    along(
                        cx,
                        &arc_text,
                        Font::DEFAULT,
                        13.0,
                        color,
                        &arc_path,
                        [0.5, 0.0, -6.0],
                    );
                    cx.shape(&stops_line, cx.rect, cx.color(Role::Accent));
                })
                .absolute()
                .inset(0.0)
                .into()
            },
            // Content
            at(
                text("Boarding pass")
                    .font(Font::BOLD)
                    .size(20.0)
                    .color(Role::OnAccent),
                [32.0, 28.0, 230.0, 28.0],
            )
            .into(),
            at(
                text(self.passenger).size(15.0).color(Role::OnAccent),
                [32.0, 58.0, 230.0, 22.0],
            )
            .into(),
            at(
                text(self.from).font(Font::BOLD).size(32.0).color(Role::Ink),
                [32.0, 216.0, 120.0, 40.0],
            )
            .into(),
            at(
                container(text(self.to).font(Font::BOLD).size(32.0).color(Role::Ink))
                    .align(AlignItems::END),
                [208.0, 216.0, 120.0, 40.0],
            )
            .into(),
            at(
                container(
                    text("Gate closes 20 minutes before departure")
                        .size(13.0)
                        .color(Role::Muted),
                )
                .align(AlignItems::CENTER),
                [32.0, 262.0, 296.0, 20.0],
            )
            .into(),
            match self.photo {
                Some(b) => at(
                    image(b).fit(Fit::Cover).radius(12.0),
                    [32.0, 324.0, 92.0, 120.0],
                )
                .into(),
                None => at(
                    spacer().bg(Role::Track).radius(12.0),
                    [32.0, 324.0, 92.0, 120.0],
                )
                .into(),
            },
            at(
                container(self.details.unwrap_or_else(|| spacer().into())),
                [140.0, 324.0, 188.0, 64.0],
            )
            .into(),
            at(
                button(text(self.check_in))
                    .color(Role::Accent)
                    .radius(20.0)
                    .padding(0.0)
                    .min_height(0.0)
                    .on_click(self.on_check_in),
                [140.0, 404.0, 188.0, 40.0],
            )
            .into(),
        ])
        .width(Ticket::SIZE.0)
        .height(Ticket::SIZE.1)
        .shrink(0.0)
        .into()
    }
}

impl From<Ticket> for Element {
    fn from(l: Ticket) -> Element {
        l.view()
    }
}

/// `w` in a box of the layout: left, top, width, height.
fn at<W: Styled>(w: W, [x, y, width, height]: [f32; 4]) -> W {
    w.absolute()
        .inset_left(x)
        .inset_top(y)
        .width(width)
        .height(height)
}

fn shape(path: Path) -> Shape {
    let (w, h) = Ticket::SIZE;
    Shape::new(path, Rect::new(0.0, 0.0, w, h))
}

/// `s` along `line`: how much of the room left lies before it, then px along
/// the line and off it.
fn along(
    cx: &mut PaintCx,
    s: &str,
    font: Font,
    size: f32,
    color: Color,
    line: &[Point],
    [share, x, y]: [f32; 3],
) {
    let spare = length(line) - cx.measure(s, font, size, None).width;
    cx.text_along(s, font, size, color, line, (spare * share + x, y));
}

fn area(edge: &[Quad]) -> Shape {
    shape(Path {
        contours: vec![edge.to_vec()],
    })
}
