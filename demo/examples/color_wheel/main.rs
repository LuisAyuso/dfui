//! A sketch of wheel-based color schemes: pick curves on the left, see a form
//! wear them on the right. `cargo run --release -p dfui-demo --example color_wheel`

mod wheel;

use dfui::path::Stroke;
use dfui::taffy::{AlignItems, AvailableSpace, JustifyContent, Size};
use dfui::widgets::{
    Container, Styled, button, checkbox, column, container, dropdown, heading, progress, provide,
    radio, row, scroll, segmented, slider, spacer, stateful_with, text, text_input, toggle,
};
use dfui::{
    App, Bitmap, Color, Element, Event, EventCx, PaintCx, Path, Rect, Role, Store, Text, Theme,
    Widget,
};
use wheel::{Curve, RING, Scheme, Stop, Tone};

#[derive(Clone, Copy)]
struct Model {
    scheme: Scheme,
}

struct Lab(Store<Model>);

impl Lab {
    fn new() -> Lab {
        Lab(Store::new(Model {
            scheme: Scheme {
                hue: 237.0,
                twist: 60.0,
                count: 3,
                steps: 20,
                min_step: 1.15,
                tint: 0.15,
                dark: false,
                black_center: false,
            },
        }))
    }
}

impl App for Lab {
    fn view(&self) -> Element {
        let store = self.0.clone();
        self.0
            .view(move |m| {
                let (theme, tones) = m.scheme.apply();
                let code = code(&theme, &tones);
                row([
                    scroll(controls(&store, m, &theme, &tones)).fill().into(),
                    provide(
                        theme,
                        container(scroll(column([form(tones), code_box(code)])).fill())
                            .bg(Role::Background)
                            .content(Role::Ink)
                            .fill(),
                    )
                    .fill()
                    .into(),
                ])
                .fill()
            })
            .fill()
            .into()
    }
    fn title(&self) -> String {
        "Color wheel".into()
    }
    fn size(&self) -> Option<(f32, f32)> {
        Some((1200.0, 900.0))
    }
}

// ---- Left: the wheel and its controls ----

fn controls(store: &Store<Model>, m: &Model, theme: &Theme, tones: &[Tone]) -> Container {
    let s = m.scheme;
    let labeled = |label: String, control: Element| {
        row([
            text(label).size(14.0).width(150.0).shrink(0.0).into(),
            control,
        ])
        .gap(12.0)
        .align(AlignItems::CENTER)
    };
    let ramp = |c: Curve| ramp(&c.stops(s.steps, s.min_step, s.dark));
    let ratio = |name: &str, a: Color, b: Color| {
        text(format!("{name} {:.1}:1", a.contrast(b)))
            .size(13.0)
            .color(Role::Muted)
            .into()
    };
    let lowest = (0..s.count)
        .map(|i| wheel::min_contrast(&s.curve(i).stops(s.steps, s.min_step, s.dark)))
        .fold(f32::INFINITY, f32::min);
    let wheel = Wheel {
        model: *m,
        tones: tones.to_vec(),
        store: store.clone(),
    };
    column([
        row([wheel.into()]).justify(JustifyContent::CENTER).into(),
        text("Drag a curve to turn the scheme, its outer end to twist it.")
            .size(13.0)
            .color(Role::Muted)
            .into(),
        labeled(
            "Curves".into(),
            segmented(["1", "2", "3", "4"], s.count - 1)
                .on_change(store.set(|m, i| m.scheme.count = i + 1))
                .grow(1.0)
                .into(),
        )
        .into(),
        labeled(
            "Scheme".into(),
            segmented(["Light", "Dark"], s.dark as usize)
                .on_change(store.set(|m, i| m.scheme.dark = i == 1))
                .grow(1.0)
                .into(),
        )
        .into(),
        labeled(
            "Wheel center".into(),
            segmented(["White", "Black"], m.scheme.black_center as usize)
                .on_change(store.set(|m, i| m.scheme.black_center = i == 1))
                .grow(1.0)
                .into(),
        )
        .into(),
        labeled(
            format!("Hue {:.0}°", s.hue),
            slider(s.hue, 0.0..=360.0)
                .on_change(store.set(|m, v| m.scheme.hue = v))
                .grow(1.0)
                .into(),
        )
        .into(),
        labeled(
            format!("Twist {:.0}°", s.twist),
            slider(s.twist, -240.0..=240.0)
                .on_change(store.set(|m, v| m.scheme.twist = v))
                .grow(1.0)
                .into(),
        )
        .into(),
        labeled(
            format!("Min contrast {:.2}", s.min_step),
            slider(s.min_step, 1.0..=1.5)
                .on_change(store.set(|m, v| m.scheme.min_step = v))
                .grow(1.0)
                .into(),
        )
        .into(),
        labeled(
            format!("Steps {}", s.steps),
            slider(s.steps as f32, 12.0..=40.0)
                .on_change(store.set(|m, v: f32| m.scheme.steps = v.round() as usize))
                .grow(1.0)
                .into(),
        )
        .into(),
        labeled(
            format!("Neutral tint {:.0}%", s.tint * 100.0),
            slider(s.tint, 0.0..=1.0)
                .on_change(store.set(|m, v| m.scheme.tint = v))
                .grow(1.0)
                .into(),
        )
        .into(),
        column(
            (0..s.count)
                .map(|i| ramp(s.curve(i)))
                .chain([ramp(s.neutral())]),
        )
        .gap(4.0)
        .into(),
        row([
            text(format!("Lowest step {lowest:.2}:1"))
                .size(13.0)
                .color(Role::Muted)
                .into(),
            ratio("Text", theme.ink, theme.background),
            ratio("Secondary", theme.muted, theme.background),
            ratio("Accent", theme.accent, theme.background),
            ratio("Outline", theme.outline, theme.background),
        ])
        .gap(14.0)
        .wrap()
        .into(),
    ])
    .gap(10.0)
    .padding(20.0)
}

fn ramp(stops: &[Stop]) -> Element {
    row(stops
        .iter()
        .map(|s| spacer().bg(s.color).height(22.0).grow(1.0).into()))
    .border(1.0, Role::Divider)
    .into()
}

const WHEEL: f32 = 400.0;
/// Room around the disc for the handles on its edge.
const MARGIN: f32 = 12.0;
/// Tones this close to the outer edge grab a curve's end.
const END: f32 = 0.15;

#[derive(Clone, Copy)]
struct Grab {
    curve: usize,
    twist: bool,
}

#[derive(Default)]
struct WheelState {
    disc: Option<(bool, Bitmap)>,
    grab: Option<Grab>,
}

struct Wheel {
    model: Model,
    tones: Vec<Tone>,
    store: Store<Model>,
}

/// `a` in -180..180.
fn wrap(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

fn disc(black_center: bool) -> Bitmap {
    const N: usize = 800;
    let mut px = Vec::with_capacity(N * N * 4);
    for i in 0..N * N {
        let at = |v: usize| (v as f32 + 0.5) / N as f32 * 2.0 - 1.0;
        let (x, y) = (at(i % N), at(i / N));
        let r = x.hypot(y);
        let tone = if black_center { 1.0 - r } else { r }.clamp(0.0, 1.0);
        let c = wheel::color((-y).atan2(x).to_degrees(), tone, 1.0);
        let cover = ((1.0 - r) * N as f32 / 2.0 + 0.5).clamp(0.0, 1.0);
        px.extend([c.r, c.g, c.b, cover].map(|v| (v * 255.0).round() as u8));
    }
    Bitmap::from_rgba8(N as u32, N as u32, px)
}

impl Wheel {
    /// Distance from the center of `tone`, as a share of the radius; its own inverse.
    fn radial(&self, tone: f32) -> f32 {
        if self.model.scheme.black_center {
            1.0 - tone
        } else {
            tone
        }
    }

    fn point(&self, r: Rect, c: &Curve, tone: f32) -> [f32; 2] {
        let [x, y] = c.point(tone);
        let d = r.w / 2.0 - MARGIN;
        [r.x + r.w / 2.0 + d * x, r.y + r.h / 2.0 - d * y]
    }

    /// Hue and tone under the pointer.
    fn pick(&self, r: Rect, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - r.x - r.w / 2.0, r.y + r.h / 2.0 - y);
        let d = dx.hypot(dy) / (r.w / 2.0 - MARGIN);
        (dy.atan2(dx).to_degrees(), self.radial(d.min(1.0)))
    }

    fn grab(&self, hue: f32, tone: f32) -> Grab {
        // The view may be a frame behind a change.
        let s = self.store.lock().scheme;
        let off = |i: usize| wrap(hue - s.curve(i).hue_at(tone)).abs();
        Grab {
            curve: (0..s.count)
                .min_by(|&a, &b| off(a).total_cmp(&off(b)))
                .unwrap_or(0),
            twist: self.radial(tone) > 1.0 - END,
        }
    }

    /// Moves the grabbed curve under the pointer.
    fn drag(&self, g: Grab, hue: f32, tone: f32) {
        self.store.update(|m| {
            let s = &mut m.scheme;
            let c = s.curve(g.curve);
            if g.twist {
                let edge = if s.black_center { 0.0 } else { 1.0 } - RING;
                // Near the current bend, so a drag past 180° doesn't flip it.
                let bend = c.twist * edge;
                let bend = bend + wrap(hue - c.hue - bend);
                s.twist = (bend / edge).clamp(-240.0, 240.0);
            } else {
                s.hue = (s.hue + hue - c.hue_at(tone)).rem_euclid(360.0);
            }
        });
    }
}

impl From<Wheel> for Element {
    fn from(w: Wheel) -> Self {
        Element::new(w)
    }
}

impl Widget for Wheel {
    fn measure(&self, _: Size<Option<f32>>, _: Size<AvailableSpace>, _: &Text) -> Size<f32> {
        Size {
            width: WHEEL,
            height: WHEEL,
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        let r = cx.rect;
        let black = self.model.scheme.black_center;
        let state = cx.state.get::<WheelState>();
        if state.disc.as_ref().is_none_or(|d| d.0 != black) {
            state.disc = Some((black, disc(black)));
        }
        let Some((_, bitmap)) = state.disc.clone() else {
            return;
        };
        let side = r.w - 2.0 * MARGIN;
        let face = Rect::new(r.x + MARGIN, r.y + MARGIN, side, side);
        cx.image(face, &bitmap, 0.0, Color::WHITE);
        cx.fill_bordered(face, side / 2.0, Color::TRANSPARENT, 1.0, cx.theme.outline);

        let dot = |cx: &mut PaintCx, [x, y]: [f32; 2], d: f32, c: Color, border: f32| {
            let edge = c.readable(Color::WHITE, Color::BLACK);
            let r = Rect::new(x - d / 2.0, y - d / 2.0, d, d);
            cx.fill_bordered(r, d / 2.0, c, border, edge);
        };
        let s = self.model.scheme;
        for (i, tone) in self.tones.iter().enumerate() {
            let c = s.curve(i);
            let line: Vec<_> = (0..=64)
                .map(|k| self.point(r, &c, k as f32 / 64.0))
                .collect();
            cx.path(
                &Path::stroke(&line, Stroke::new(4.0)),
                Color::BLACK.alpha(0.5),
            );
            cx.path(&Path::stroke(&line, Stroke::new(2.0)), Color::WHITE);
            for stop in c.stops(s.steps, s.min_step, s.dark) {
                dot(cx, self.point(r, &c, stop.tone), 8.0, stop.color, 1.0);
            }
            for stop in [tone.soft, tone.on_soft] {
                dot(cx, self.point(r, &c, stop.tone), 13.0, stop.color, 2.0);
            }
            dot(
                cx,
                self.point(r, &c, tone.strong.tone),
                20.0,
                tone.strong.color,
                3.0,
            );
            let end = self.point(r, &c, self.radial(1.0));
            dot(cx, end, 16.0, cx.theme.surface, 2.0);
        }
    }

    fn event(&self, ev: &Event, cx: &mut EventCx) {
        match *ev {
            Event::PointerDown { x, y } if cx.hit(x, y) => {
                let (hue, tone) = self.pick(cx.rect, x, y);
                cx.state.get::<WheelState>().grab = Some(self.grab(hue, tone));
                cx.capture();
            }
            Event::PointerMove { x, y } => {
                if let Some(g) = cx.state.get::<WheelState>().grab {
                    let (hue, tone) = self.pick(cx.rect, x, y);
                    self.drag(g, hue, tone);
                }
            }
            Event::PointerUp { .. } | Event::Cancel => {
                cx.state.get::<WheelState>().grab = None;
            }
            _ => {}
        }
    }
}

// ---- Right: a form in the scheme ----

#[derive(Default)]
struct Form {
    name: String,
    email: String,
    country: usize,
    plan: usize,
    volume: f32,
    news: bool,
    terms: bool,
    sent: bool,
}

const PLANS: [(&str, &str); 3] = [
    ("Basic", "One project"),
    ("Team", "Ten projects"),
    ("Studio", "No limits"),
];

fn form(tones: Vec<Tone>) -> Element {
    // Schemes with fewer curves reuse them in turn.
    let tone = move |i: usize| tones[i % tones.len()];
    let start = || Form {
        volume: 0.6,
        news: true,
        ..Form::default()
    };
    stateful_with(start, move |f: &Form, h| {
        let field = |label: &str, input: Element| {
            column([text(label).size(13.0).color(Role::Muted).into(), input]).gap(4.0)
        };
        let notice = |t: Tone, s: &str| {
            container(text(s).size(14.0))
                .bg(t.soft.color)
                .content(t.on_soft.color)
                .radius(8.0)
                .padding_xy(14.0, 10.0)
        };
        let tag = |t: Tone, s: &str| {
            container(text(s).size(13.0))
                .bg(t.strong.color)
                .content(t.on_strong)
                .radius(12.0)
                .padding_xy(12.0, 4.0)
                .into()
        };
        let ready = f.terms && !f.name.is_empty() && f.email.contains('@');
        let status = match (f.sent, ready) {
            (true, _) => "Account created. Check your inbox.",
            (_, true) => "Everything is filled in.",
            _ => "Name, email and terms are required.",
        };
        column([
            heading("Create your account").into(),
            text("Fourteen days free, then billed monthly.")
                .color(Role::Muted)
                .into(),
            row([
                tag(tone(0), "New"),
                tag(tone(1), "Popular"),
                tag(tone(2), "Beta"),
                tag(tone(3), "Sale"),
            ])
            .gap(8.0)
            .wrap()
            .into(),
            container(
                column([
                    field(
                        "Name",
                        text_input(f.name.as_str())
                            .placeholder("Ada Lovelace")
                            .on_change(h.set(|f: &mut Form, v| f.name = v))
                            .into(),
                    )
                    .into(),
                    field(
                        "Email",
                        text_input(f.email.as_str())
                            .placeholder("ada@example.com")
                            .on_change(h.set(|f: &mut Form, v| f.email = v))
                            .into(),
                    )
                    .into(),
                    field(
                        "Country",
                        dropdown(["Austria", "Spain", "Portugal", "Japan"], f.country)
                            .on_change(h.set(|f: &mut Form, v| f.country = v))
                            .into(),
                    )
                    .into(),
                ])
                .gap(14.0),
            )
            .bg(Role::Surface)
            .border(1.0, Role::Divider)
            .radius(12.0)
            .padding(16.0)
            .into(),
            column(PLANS.iter().enumerate().map(|(i, (name, about))| {
                radio(
                    f.plan == i,
                    row([
                        text(*name).into(),
                        text(*about).size(14.0).color(Role::Muted).into(),
                    ])
                    .gap(10.0)
                    .align(AlignItems::CENTER),
                )
                .on_select(h.with(move |f| f.plan = i))
                .into()
            }))
            .gap(4.0)
            .into(),
            field(
                "Storage",
                slider(f.volume, 0.0..=1.0)
                    .accent(tone(1).strong.color)
                    .on_change(h.set(|f: &mut Form, v| f.volume = v))
                    .into(),
            )
            .into(),
            progress(f.volume).accent(tone(2).strong.color).into(),
            row([
                text("Send me news").grow(1.0).into(),
                toggle(f.news)
                    .accent(tone(1).strong.color)
                    .on_change(h.set(|f: &mut Form, v| f.news = v))
                    .into(),
            ])
            .align(AlignItems::CENTER)
            .into(),
            row([
                checkbox(f.terms)
                    .on_change(h.set(|f: &mut Form, v| f.terms = v))
                    .into(),
                text("I accept the terms").into(),
            ])
            .gap(8.0)
            .align(AlignItems::CENTER)
            .into(),
            notice(tone(if ready || f.sent { 1 } else { 2 }), status).into(),
            row([
                button(text("Create account"))
                    .enabled(ready)
                    .on_click(h.with(|f| f.sent = true))
                    .into(),
                button(text("Reset"))
                    .color(Role::Surface)
                    .on_click(h.with(|f| *f = Form::default()))
                    .into(),
            ])
            .gap(10.0)
            .into(),
        ])
        .gap(16.0)
        .padding(28.0)
    })
    .into()
}

/// The scheme as constants to paste into an app.
fn code(theme: &Theme, tones: &[Tone]) -> String {
    let hex = |c: Color| {
        let [r, g, b] = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8);
        format!("Color::hex(0x{r:02x}{g:02x}{b:02x})")
    };
    let mut s = String::from("use dfui::{Color, Theme};\n\npub const THEME: Theme = Theme {\n");
    for (name, color) in [
        ("background", theme.background),
        ("surface", theme.surface),
        ("ink", theme.ink),
        ("muted", theme.muted),
        ("accent", theme.accent),
        ("on_accent", theme.on_accent),
        ("selected", theme.selected),
        ("track", theme.track),
        ("outline", theme.outline),
        ("divider", theme.divider),
        ("inverse", theme.inverse),
        ("on_inverse", theme.on_inverse),
    ] {
        s += &format!("    {name}: {},\n", hex(color));
    }
    s += "};\n\n/// Per curve: strong fill, content on it, soft fill, content on it.\n";
    s += &format!("pub const TONES: [[Color; 4]; {}] = [\n", tones.len());
    for t in tones {
        s += "    [\n";
        for c in [t.strong.color, t.on_strong, t.soft.color, t.on_soft.color] {
            s += &format!("        {},\n", hex(c));
        }
        s += "    ],\n";
    }
    s + "];\n"
}

fn code_box(code: String) -> Element {
    let shown = text(code.trim_end()).size(13.0);
    column([
        row([
            text("Rust code").grow(1.0).into(),
            button(text("Copy"))
                .on_click(move |cx| cx.copy(code.as_str()))
                .into(),
        ])
        .align(AlignItems::CENTER)
        .into(),
        container(shown)
            .bg(Role::Surface)
            .border(1.0, Role::Divider)
            .radius(8.0)
            .padding(14.0)
            .into(),
    ])
    .gap(10.0)
    .padding(28.0)
    .padding_top(0.0)
    .into()
}

fn main() {
    dfui::run(Lab::new());
}

#[cfg(test)]
mod tests {
    use super::*;
    use dfui::Bench;

    fn drag(b: &mut Bench<Lab>, from: [f32; 2], to: [f32; 2]) {
        b.event(Event::PointerDown {
            x: from[0],
            y: from[1],
        });
        b.event(Event::PointerMove { x: to[0], y: to[1] });
        b.event(Event::PointerUp { x: to[0], y: to[1] });
        b.settle();
    }

    #[test]
    fn dragging_turns_and_twists() {
        for black_center in [false, true] {
            let lab = Lab::new();
            let store = lab.0.clone();
            store.update(|m| {
                m.scheme.black_center = black_center;
                m.scheme.hue = 0.0;
                m.scheme.twist = 0.0;
            });
            let mut b = Bench::new(lab, (1200.0, 900.0));
            b.settle();
            // The left half is 600 wide, the wheel centered below 20 px of padding.
            let (cx, cy, r) = (300.0, 220.0, WHEEL / 2.0 - MARGIN);
            drag(&mut b, [cx + r / 2.0, cy], [cx, cy - r / 2.0]);
            let s = store.lock().scheme;
            assert!((s.hue - 90.0).abs() < 1.0, "hue {}", s.hue);
            assert_eq!(s.twist, 0.0);

            let a = 45f32.to_radians();
            drag(&mut b, [cx, cy - r], [cx + r * a.cos(), cy - r * a.sin()]);
            let s = store.lock().scheme;
            let want = if black_center { 90.0 } else { -90.0 };
            assert!((s.hue - 90.0).abs() < 1.0, "hue {}", s.hue);
            assert!((s.twist - want).abs() < 1.0, "twist {}", s.twist);
        }
    }

    /// Writes each scheme's image and code to `target/color_wheel/`.
    #[test]
    #[ignore = "needs a GPU"]
    fn shots() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/color_wheel");
        std::fs::create_dir_all(dir).unwrap();
        for (name, dark, black_center, count) in
            [("light", false, false, 3), ("dark", true, true, 4)]
        {
            let lab = Lab::new();
            lab.0.update(|m| {
                m.scheme.dark = dark;
                m.scheme.count = count;
                m.scheme.black_center = black_center;
            });
            let (theme, tones) = lab.0.lock().scheme.apply();
            std::fs::write(format!("{dir}/{name}.rs"), code(&theme, &tones)).unwrap();
            let mut b = dfui::Bench::new(lab, (1200.0, 1500.0));
            b.advance(std::time::Duration::from_secs(2));
            let p = b.shot(1.0);
            image::save_buffer(
                format!("{dir}/{name}.png"),
                &p.rgba,
                p.width,
                p.height,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
}
