//! A word morphing between two fonts, glyph by glyph, from their outlines:
//! `cargo run -p dfui-demo --release --example font_morph -- [to.ttf] [--frames dir]`.
//! `--frames` writes one loop as PNGs, e.g. for a GIF.

use std::time::Duration;

use dfui::anim::Morph;
use dfui::taffy::{Dimension, Size, Style};
use dfui::{App, Bench, Color, Element, Font, Instant, PaintCx, Path, Text, Widget};

const WORD: &str = "Morph";
const SIZE: f32 = 150.0;
const VIEW: (f32, f32) = (640.0, 260.0);
/// Seconds for there and back, holds included.
const PERIOD: f32 = 4.0;
const FPS: u32 = 30;

struct Word(Vec<Morph>);

impl Widget for Word {
    fn style(&self) -> Style {
        Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::percent(1.0),
            },
            ..Style::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        cx.request_frame();
        let now = cx.now;
        let start = cx.with_state(|s: &mut Option<Instant>, _| *s.get_or_insert(now));
        let f = (now - start).as_secs_f32() % PERIOD / PERIOD;
        let tri = if f < 0.5 { f * 2.0 } else { 2.0 - f * 2.0 };
        let v = ((tri - 0.15) / 0.7).clamp(0.0, 1.0);
        let t = v * v * (3.0 - 2.0 * v);
        let (x, y) = (cx.rect.x, cx.rect.y + (cx.rect.h - SIZE * 1.2) / 2.0);
        for m in &self.0 {
            cx.path(&m.at(t).offset(x, y), Color::hex(0x1d2030));
        }
    }
}

struct Lab(Font);

impl App for Lab {
    fn view(&self) -> Element {
        let text = Text::default();
        let word = |font| {
            let width = text.layout(WORD, font, SIZE, None).width;
            (text.glyph_paths(WORD, font, SIZE).into_iter())
                .map(|p| p.offset((VIEW.0 - width) / 2.0, 0.0))
                .collect::<Vec<Path>>()
        };
        let (a, b) = (word(Font::DEFAULT), word(self.0));
        Element::new(Word(
            a.iter().zip(&b).map(|(a, b)| Morph::new(a, b)).collect(),
        ))
    }
    fn background(&self) -> Color {
        Color::hex(0xf4f1ea)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let frames = args
        .iter()
        .position(|a| a == "--frames")
        .map(|i| &args[i + 1]);
    let font = (args.iter().enumerate())
        .find(|&(i, a)| !a.starts_with("--") && (i == 0 || args[i - 1] != "--frames"))
        .map_or(
            "/usr/share/fonts/liberation/LiberationSerif-Italic.ttf",
            |(_, a)| a,
        );
    let bytes = std::fs::read(font).unwrap_or_else(|e| panic!("{font}: {e}"));
    let app = Lab(Font(bytes.leak()));
    let Some(dir) = frames else {
        return dfui::run(app);
    };
    std::fs::create_dir_all(dir).unwrap();
    let mut bench = Bench::new(app, VIEW);
    for i in 0..(PERIOD * FPS as f32) as u32 {
        let p = bench.shot(1.0);
        let file = format!("{dir}/{i:04}.png");
        image::save_buffer(&file, &p.rgba, p.width, p.height, image::ColorType::Rgba8).unwrap();
        bench.advance(Duration::from_secs(1) / FPS);
    }
}
