mod localization;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dfui::anim::{Lerp, Morph, ease};
use dfui::model::{Keyed, Row, Tree};
use dfui::taffy::{AlignItems, Dimension, JustifyContent, Size, Style};
use dfui::widgets::{
    Column, Overlay, Overlays, Shown, Snapshot, Styled, badge, bottom_sheet, button, checkbox,
    chip, choice_chip, column, container, dialog, drawer, dropdown, future_builder, icon,
    icon_button, image, list, number_input, opacity, overlay, overlays, progress, provide, radio,
    row, scroll, segmented, side_panel, slider, snackbar, snackbar_action, spacer, spinner,
    stacked_progress, stateful, stateful_with, stream_builder, table, tabs, text, text_input,
    toggle, tooltip, tree_view, wait_bar, wait_text,
};
use dfui::{
    Animated, App, Bitmap, Color, Direction, Element, Elevation, EventCx, Font, Handle, PaintCx,
    Path, Rect, Role, Scope, Theme, Widget,
};
use futures_channel::{mpsc, oneshot};

const CHIPS: [u32; 5] = [0xe25c5c, 0xe0a23b, 0x4cae6e, 0x3b9ee0, 0x8a5ce2];

/// The app owns external services and hands them to the UI through providers.
#[derive(Default)]
pub struct Demo {
    jobs: Jobs,
    dark: Rc<Cell<bool>>,
    /// The page it opens on.
    tab: usize,
    direction: Direction,
}

impl App for Demo {
    fn view(&self) -> Element {
        let (dark, tab) = (self.dark.clone(), self.tab);
        let screen = overlays(move |ov| {
            let dark = dark.clone();
            let init = move || Screen {
                tab,
                ..Screen::default()
            };
            stateful_with(init, move |s: &Screen, h| s.view(h, ov, &dark)).fill()
        });
        // Grows to the window so each page's scroll is bounded.
        let screen = provide(self.direction, screen.grow(1.0)).grow(1.0);
        provide(self.jobs.clone(), screen).into()
    }

    fn theme(&self) -> Theme {
        match self.dark.get() {
            true => Theme::dark(),
            false => Theme::default(),
        }
    }
}

/// App-wide UI state, owned by the root `stateful`.
struct Screen {
    count: i32,
    items: Vec<Item>,
    /// List, table or tree, on the Cards page.
    cards_view: usize,
    playing: bool,
    tab: usize,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            count: 0,
            items: (1..=12).map(Item).collect(),
            cards_view: 0,
            playing: true,
            tab: 0,
        }
    }
}

const PAGES: [&str; 8] = [
    "Basics",
    "Controls",
    "Overlays",
    "Motion",
    "Cards",
    "Async",
    "Images",
    "Localization",
];

impl Screen {
    fn view(&self, h: Handle<Screen>, ov: Handle<Overlays>, dark: &Rc<Cell<bool>>) -> Element {
        let set_dark = dark.clone();
        let header = row([
            text("dfui").font(Font::BOLD).size(28.0).into(),
            spacer().grow(1.0).into(),
            text("Dark mode").into(),
            toggle(dark.get())
                .on_change(move |cx, on| {
                    set_dark.set(on);
                    // The theme is the app's; this only asks for a rebuild.
                    cx.update(h, |_| {});
                })
                .into(),
        ])
        .align(AlignItems::CENTER)
        .gap(12.0);
        let pages: Element = tabs(PAGES, self.tab)
            .on_change(h.set(|ui, v| ui.tab = v))
            .into();

        let page = match self.tab {
            0 => self.basics(h),
            1 => controls(),
            2 => popups(ov),
            3 => self.motion(h),
            4 => self.cards(h),
            5 => jobs(),
            6 => gallery(ov),
            _ => localization::page(),
        };
        // The Cards page scrolls itself, virtualized.
        let body: Element = if self.tab == 4 {
            container(page).padding(4.0).fill().into()
        } else {
            let mut body = scroll(container(page).padding(4.0)).grow(1.0);
            // Zero basis, so the page's height doesn't push the screen past the window.
            body.style_mut().flex_basis = Dimension::length(0.0);
            body.into()
        };
        column([
            header.into(),
            pages,
            // Keyed per page so each keeps its own scroll offset.
            body.key(self.tab as u64),
        ])
        .padding(20.0)
        .gap(16.0)
        .grow(1.0)
        .bg(Role::Background)
        .into()
    }

    fn basics(&self, h: Handle<Screen>) -> Element {
        let greeting = stateful(|name: &String, h| {
            let hi = if name.is_empty() {
                "Hi!".into()
            } else {
                format!("Hi, {name}!")
            };
            row([
                text_input(name.clone())
                    .placeholder("Your name")
                    .on_change(h.set(|ui, v| *ui = v))
                    .grow(1.0)
                    .into(),
                text(hi).size(18.0).into(),
            ])
            .align(AlignItems::CENTER)
            .gap(12.0)
        });

        let password = stateful(|pw: &String, h| {
            text_input(pw.clone())
                .password()
                .placeholder("Password")
                .on_change(h.set(|ui, v| *ui = v))
        });

        let counter = row([
            button(text("−").size(22.0))
                .on_click(h.with(|ui| ui.count -= 1))
                .width(64.0)
                .into(),
            text(self.count.to_string()).size(22.0).into(),
            button(text("+").size(22.0))
                .on_click(h.with(|ui| ui.count += 1))
                .width(64.0)
                .into(),
        ])
        .align(AlignItems::CENTER)
        .gap(16.0);

        let chips = row(CHIPS.iter().enumerate().map(|(i, &c)| {
            container(text(format!("chip {i}")).size(14.0).color(Color::WHITE))
                .bg(Color::hex(c))
                .radius(999.0)
                .padding_xy(12.0, 6.0)
                .into()
        }))
        .wrap()
        .gap(8.0);

        column([
            section("Text input", greeting.into()),
            section("Password", password.into()),
            section("Buttons", counter.into()),
            section("Wrapping row", chips.into()),
            section(
                "Fonts",
                row([
                    text("Regular").into(),
                    text("Bold").font(Font::BOLD).into(),
                    text("Italic").font(Font::ITALIC).into(),
                    text("Bold italic").font(Font::BOLD_ITALIC).into(),
                ])
                .wrap()
                .gap(12.0)
                .into(),
            ),
            text("Shapes are distance fields and glyphs are evaluated from their outlines, so both stay crisp at any size. Resize the window to watch the flex layout reflow, and this paragraph end in an ellipsis once it needs more than three lines.")
                .max_lines(3)
                .size(15.0)
                .color(Role::Muted)
                .into(),
        ])
        .gap(16.0)
        .into()
    }

    fn motion(&self, h: Handle<Screen>) -> Element {
        let shapes = row([
            MorphShape {
                playing: self.playing,
                shapes: rect_hexagon,
            }
            .into(),
            MorphShape {
                playing: self.playing,
                shapes: d_to_o,
            }
            .into(),
            Pulse {
                playing: self.playing,
            }
            .into(),
            button(text(if self.playing { "Pause" } else { "Resume" }))
                .on_click(h.with(|ui| ui.playing = !ui.playing))
                .color(Role::Track)
                .width(96.0)
                .into(),
        ])
        .align(AlignItems::CENTER)
        .gap(12.0);

        let playing = self.playing;
        let zoom = stateful(move |typed: &String, h| {
            column([
                text_input(typed.clone())
                    .placeholder("Type a character")
                    .on_change(h.set(|ui, v| *ui = v))
                    .into(),
                Zoom {
                    // The latest typed character.
                    ch: typed.chars().last().unwrap_or('g'),
                    playing,
                }
                .into(),
            ])
            .gap(12.0)
        });

        let fade = stateful(|&dim: &bool, h| {
            row([
                button(text(if dim { "Show" } else { "Dim" }))
                    .color(Role::Track)
                    .on_click(h.with(|d| *d = !*d))
                    .width(96.0)
                    .into(),
                opacity(if dim { 0.2 } else { 1.0 }, text("Fades to a new opacity"))
                    .ease(Duration::from_millis(400))
                    .into(),
            ])
            .align(AlignItems::CENTER)
            .gap(12.0)
        });

        column([
            section("Morphs and easing", shapes.into()),
            section("Opacity", fade.into()),
            zoom.into(),
        ])
        .gap(16.0)
        .into()
    }

    fn cards(&self, h: Handle<Screen>) -> Element {
        let next = |s: &Screen| s.items.iter().map(|i| i.0).max().unwrap_or(0) + 1;
        let add = button(text("Add")).on_click(h.with(move |ui| {
            let n = next(ui);
            ui.items.insert(0, Item(n));
        }));
        let many = button(text("+100"))
            .on_click(h.with(move |ui| {
                let n = next(ui);
                ui.items.extend((n..n + 100).map(Item));
            }))
            .color(Role::Track);
        let shuffle = button(text("Shuffle"))
            .on_click(h.with(|ui| {
                // Deterministic shuffle: a fixed stride through the list.
                let n = ui.items.len();
                let stride = (1..n)
                    .rev()
                    .find(|k| gcd(*k, n) == 1 && *k < n * 2 / 3)
                    .unwrap_or(1);
                ui.items = (0..n).map(|i| ui.items[i * stride % n].clone()).collect();
            }))
            .color(Role::Track);
        let views = segmented(["List", "Table", "Tree"], self.cards_view)
            .on_change(h.set(|ui, v| ui.cards_view = v));
        let controls = row([add.into(), many.into(), shuffle.into()])
            .gap(8.0)
            .wrap();
        let items = self.items.clone();
        let body: Element = match self.cards_view {
            0 => list(items, move |it: &Item| {
                container(card(it.0, h)).padding_xy(0.0, 6.0)
            })
            .fill()
            .into(),
            1 => panel_fill(
                table(
                    items,
                    vec![
                        Column::new("#", |it: &Item| text(it.0.to_string()))
                            .width(64.0)
                            .sort_by(|a: &Item, b| a.0.cmp(&b.0)),
                        Column::new("Name", |it: &Item| text(it.name()))
                            .sort_by(|a: &Item, b| a.name().cmp(&b.name())),
                        Column::new("Size", |it: &Item| {
                            text(format!("{} kB", it.size())).color(Role::Muted)
                        })
                        .width(96.0)
                        .sort_by(|a: &Item, b| a.size().cmp(&b.size())),
                        Column::new("", move |it: &Item| remove(it.0, h)).width(64.0),
                    ],
                )
                .fill()
                .into(),
            ),
            _ => panel_fill(
                tree_view(groups(&items), move |node: &Node, _: &Row| -> Element {
                    match node {
                        Node::Group(g, count) => row([
                            container(spacer())
                                .bg(Color::hex(CHIPS[*g]))
                                .radius(6.0)
                                .width(12.0)
                                .height(12.0)
                                .into(),
                            text(format!("{} ({count})", GROUPS[*g])).into(),
                        ])
                        .align(AlignItems::CENTER)
                        .gap(10.0)
                        .padding_xy(0.0, 12.0)
                        .into(),
                        Node::Card(n) => {
                            row([text(Item(*n).name()).grow(1.0).into(), remove(*n, h)])
                                .align(AlignItems::CENTER)
                                .padding_xy(0.0, 4.0)
                                .into()
                        }
                    }
                })
                .fill()
                .into(),
            ),
        };
        column([views.into(), controls.into(), body])
            .gap(12.0)
            .fill()
            .into()
    }
}

/// One card: a number, keyed by it, with data derived from it for the table.
#[derive(Clone)]
struct Item(u32);

impl Keyed for Item {
    fn key(&self) -> u64 {
        self.0 as u64
    }
}

impl Item {
    fn name(&self) -> String {
        const WORDS: [&str; 8] = [
            "Amber", "Birch", "Cobalt", "Dune", "Ember", "Fjord", "Garnet", "Haze",
        ];
        format!("{} {}", WORDS[self.0 as usize * 5 % 8], self.0)
    }
    fn size(&self) -> u32 {
        self.0 * 37 % 100 + 4
    }
}

const GROUPS: [&str; 3] = ["Small", "Medium", "Large"];

/// Tree rows: a size group with its card count, or a card.
#[derive(Clone)]
enum Node {
    Group(usize, usize),
    Card(u32),
}

impl Keyed for Node {
    fn key(&self) -> u64 {
        match self {
            // Above any card number.
            Node::Group(g, _) => u64::MAX - *g as u64,
            Node::Card(n) => *n as u64,
        }
    }
}

/// Cards grouped by size.
fn groups(items: &[Item]) -> Tree<Node> {
    let group = |it: &Item| (it.size() as usize * 3 / 104).min(2);
    let mut t = Tree::new();
    for g in 0..3 {
        let count = items.iter().filter(|it| group(it) == g).count();
        let key = t.push(None, Node::Group(g, count));
        for it in items.iter().filter(|it| group(it) == g) {
            t.push(Some(key), Node::Card(it.0));
        }
    }
    t
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// A "×" that removes card `n`.
fn remove(n: u32, root: Handle<Screen>) -> Element {
    button(text("×").size(20.0))
        .on_click(root.with(move |ui| ui.items.retain(|i| i.0 != n)))
        .color(Role::Track)
        .flat()
        .into()
}

/// A panel that takes the space left, for tables and trees.
fn panel_fill(body: Element) -> Element {
    container(body)
        .bg(Role::Surface)
        .border(1.0, Role::Divider)
        .padding(1.0)
        .fill()
        .into()
}

/// External state: a job runner the app owns. Each job runs on its own
/// thread and reports entries over a channel, consumed as a `Stream`.
// ponytail: OS threads, so not on wasm; a timer future would serve the web port.
#[derive(Clone)]
struct Jobs {
    every: Duration,
    entries: u32,
}

impl Default for Jobs {
    fn default() -> Self {
        Jobs {
            every: Duration::from_millis(300),
            entries: 20,
        }
    }
}

impl Jobs {
    fn start(&self, run: u32) -> mpsc::UnboundedReceiver<String> {
        let (tx, rx) = mpsc::unbounded();
        let (every, entries) = (self.every, self.entries);
        std::thread::spawn(move || {
            let t0 = Instant::now();
            for i in 1..=entries {
                std::thread::sleep(every);
                let entry = format!(
                    "Job {run} · entry {i} · {:.1} s",
                    t0.elapsed().as_secs_f32()
                );
                // Fails once the list is gone, which ends the job.
                if tx.unbounded_send(entry).is_err() {
                    return;
                }
            }
        });
        rx
    }
}

/// A background job streams entries into a list; restarting or leaving the
/// page drops the stream, which stops the job.
fn jobs() -> Element {
    stateful(|&run: &u32, h| {
        let start = button(text(if run == 0 { "Start job" } else { "Restart job" }))
            .on_click(h.with(|ui| *ui += 1));
        let log: Element = if run == 0 {
            text("A background thread sends an entry every 300 ms; a stream builder collects them.")
                .size(15.0)
                .color(Role::Muted)
                .into()
        } else {
            stream_builder(
                run,
                move |scope: Scope| scope.get::<Jobs>().expect("Jobs is provided").start(run),
                |snap: &Snapshot<Vec<String>>| {
                    let n = snap.data.len();
                    let status = if snap.done {
                        format!("Done, {n} entries")
                    } else {
                        format!("Running… {n} entries")
                    };
                    let rows = snap.data.iter().rev().map(|e| {
                        container(text(e).size(15.0))
                            .padding_xy(12.0, 8.0)
                            .bg(Role::Surface)
                            .radius(8.0)
                            .into()
                    });
                    column([
                        text(status).size(14.0).color(Role::Muted).into(),
                        scroll(column(rows).gap(6.0)).height(320.0).into(),
                    ])
                    .gap(8.0)
                },
            )
            .into()
        };
        column([section("Background job", start.into()), log]).gap(16.0)
    })
    .into()
}

/// Downloads and decodes a PNG on its own thread; the UI only sees the `Bitmap`.
// ponytail: a thread per image; a small pool if pages ever load hundreds.
fn fetch(url: String) -> oneshot::Receiver<Result<Bitmap, String>> {
    let (tx, rx) = oneshot::channel();
    std::thread::spawn(move || {
        let load = || -> Result<Bitmap, Box<dyn std::error::Error>> {
            let png = ureq::get(&url).call()?.body_mut().read_to_vec()?;
            let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png)?;
            let img = img.to_rgba8();
            Ok(Bitmap::from_rgba8(
                img.width(),
                img.height(),
                img.into_raw(),
            ))
        };
        // Fails once the tile is gone; nothing to do then.
        let _ = tx.send(load().map_err(|e| e.to_string()));
    });
    rx
}

/// Placeholder images from placehold.co, each downloaded in the background
/// and shown once decoded. A tap opens one, flying from its tile.
fn gallery(ov: Handle<Overlays>) -> Element {
    let tiles = (1..=24u32).map(|n| {
        let [bg, fg] = [CHIPS[n as usize % CHIPS.len()], 0xffffff];
        let url = format!("https://placehold.co/600x400/{bg:06x}/{fg:06x}/png?text=Poster+{n}");
        future_builder(
            n,
            move |_| async move { fetch(url).await.unwrap_or_else(|e| Err(e.to_string())) },
            move |snap: &Snapshot<Option<Result<Bitmap, String>>>| -> Element {
                match &snap.data {
                    Some(Ok(b)) => {
                        let photo = b.clone();
                        button(image(b.clone()).fill_width().radius(12.0).hero(n))
                            .flat()
                            .color(Role::Track)
                            .radius(12.0)
                            .padding(0.0)
                            .on_click(move |cx| {
                                let photo = photo.clone();
                                ov.show(cx, move |me| {
                                    let large = image(photo.clone())
                                        .width((dfui::window_size().0 - 40.0).min(560.0))
                                        .radius(12.0);
                                    overlay(large.hero(n))
                                        .modal(Color::BLACK.alpha(0.6))
                                        .fade_in()
                                        .on_dismiss(move |cx| me.close(cx))
                                        .align(AlignItems::CENTER)
                                        .justify(JustifyContent::CENTER)
                                })
                            })
                            .into()
                    }
                    other => {
                        let msg = match other {
                            Some(Err(e)) => e.as_str(),
                            _ => "Loading…",
                        };
                        let mut tile = container(text(msg).size(14.0).color(Role::Muted))
                            .bg(Role::Track)
                            .radius(12.0)
                            .fill_width()
                            .align(AlignItems::CENTER)
                            .justify(JustifyContent::CENTER);
                        tile.style_mut().aspect_ratio = Some(1.5);
                        tile.into()
                    }
                }
            },
        )
        .width(300.0)
        .into()
    });
    column([
        text("Tap a photo to see the hero animation: it flies from its tile to the middle, and back when you tap outside it.")
            .size(15.0)
            .color(Role::Muted)
            .into(),
        row(tiles).wrap().gap(12.0).into(),
    ])
    .gap(16.0)
    .into()
}

/// A titled group: muted heading over `body`.
fn section(title: &str, body: Element) -> Element {
    column([text(title).size(14.0).color(Role::Muted).into(), body])
        .gap(8.0)
        .fill_width()
        .into()
}

/// Seconds for one sweep of the dot across the track.
const SWEEP: f32 = 1.2;
/// Seconds for the zoom to grow or shrink once.
const ZOOM_SWEEP: f32 = 3.0;

#[derive(Default)]
struct PulseState {
    /// Sweeps travelled; accumulates frame time scaled by `speed`.
    phase: f32,
    last: Option<Instant>,
    /// 1 while playing, 0 while paused; eased so the dot glides to a stop.
    speed: Animated<f32>,
}

impl PulseState {
    /// Advances to `now` at one sweep per `sweep` seconds; returns the dot's
    /// position in 0..=1 and whether it still moves (and so needs another frame).
    fn advance(&mut self, playing: bool, now: Instant, sweep: f32) -> (f32, bool) {
        let target = if playing { 1.0 } else { 0.0 };
        self.speed
            .to(target, now, Duration::from_millis(600), ease::in_out_cubic);
        let speed = self.speed.get(now);
        if let Some(last) = self.last {
            self.phase += (now - last).as_secs_f32() * speed / sweep;
        }
        // Speed eases up from 0 on resume, so a long pause adds nothing.
        self.last = Some(now);
        let moving = speed > 0.0 || self.speed.running(now);
        let p = self.phase % 2.0;
        (
            ease::in_out_cubic(if p < 1.0 { p } else { 2.0 - p }),
            moving,
        )
    }
}

/// A dot swinging along a track; pausing eases it to a halt instead of freezing it.
struct Pulse {
    playing: bool,
}

impl Widget for Pulse {
    fn style(&self) -> Style {
        Style {
            size: Size {
                width: Dimension::auto(),
                height: Dimension::length(36.0),
            },
            flex_grow: 1.0,
            ..Style::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        let now = cx.now;
        let (t, moving) = cx
            .state
            .get::<PulseState>()
            .advance(self.playing, now, SWEEP);
        if moving {
            cx.request_frame();
        }

        let r = cx.rect;
        cx.fill(r, r.h / 2.0, cx.color(Role::Track));
        let d = r.h - 8.0;
        let x = r.x + 4.0 + t * (r.w - d - 8.0);
        let dot = cx.color(Role::Accent).lerp(Color::hex(CHIPS[4]), t);
        cx.fill(Rect::new(x, r.y + 4.0, d, d), d / 2.0, dot);
    }
}

impl From<Pulse> for Element {
    fn from(w: Pulse) -> Self {
        Element::new(w)
    }
}

/// The two outlines a `MorphShape` swings between, for a `w`×`h` box.
type Shapes = fn(&PaintCx, f32, f32) -> (Path, Path);

#[derive(Default)]
struct MorphState {
    pulse: PulseState,
    /// Built for the box size it was made for.
    morph: Option<((f32, f32), Morph)>,
}

/// Morphs back and forth between two outlines, paused along with the pulse.
struct MorphShape {
    playing: bool,
    shapes: Shapes,
}

impl Widget for MorphShape {
    fn style(&self) -> Style {
        Style {
            size: Size {
                width: Dimension::length(48.0),
                height: Dimension::length(48.0),
            },
            flex_shrink: 0.0,
            ..Style::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        let size = (r.w, r.h);
        let fresh = match &cx.state.get::<MorphState>().morph {
            Some((s, _)) => *s != size,
            None => true,
        };
        if fresh {
            let (a, b) = (self.shapes)(cx, r.w, r.h);
            cx.state.get::<MorphState>().morph = Some((size, Morph::new(&a, &b)));
        }
        let s = cx.state.get::<MorphState>();
        let (t, moving) = s.pulse.advance(self.playing, now, SWEEP);
        let path = s.morph.as_ref().unwrap().1.at(t).offset(r.x, r.y);
        if moving {
            cx.request_frame();
        }
        cx.path(&path, cx.color(Role::Accent).lerp(Color::hex(CHIPS[4]), t));
    }
}

impl From<MorphShape> for Element {
    fn from(w: MorphShape) -> Self {
        Element::new(w)
    }
}

fn rect_hexagon(_: &PaintCx, w: f32, h: f32) -> (Path, Path) {
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (rw, rh) = (w * 0.4, h * 0.28);
    let rect = Path::polygon(&[
        [cx - rw, cy - rh],
        [cx + rw, cy - rh],
        [cx + rw, cy + rh],
        [cx - rw, cy + rh],
    ]);
    let r = w.min(h) * 0.46;
    let corner = |k: usize| {
        // Pointy top: the rect's long edges are cut at the tips.
        let a = std::f32::consts::FRAC_PI_3 * k as f32 - std::f32::consts::FRAC_PI_2;
        [cx + r * a.cos(), cy + r * a.sin()]
    };
    (rect, Path::polygon(&(0..6).map(corner).collect::<Vec<_>>()))
}

fn d_to_o(cx: &PaintCx, w: f32, h: f32) -> (Path, Path) {
    let glyph = |c| {
        centered(
            cx.glyph_path(Font::DEFAULT, c, 44.0).unwrap_or_default(),
            w,
            h,
        )
    };
    (glyph('D'), glyph('O'))
}

/// Bounding box of `p` as (min, max) corners.
fn bounds(p: &Path) -> ([f32; 2], [f32; 2]) {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for q in p.contours.iter().flatten().flatten() {
        lo = [lo[0].min(q[0]), lo[1].min(q[1])];
        hi = [hi[0].max(q[0]), hi[1].max(q[1])];
    }
    (lo, hi)
}

/// `p` moved so its bounding box is centred in a `w`×`h` box at the origin.
fn centered(p: Path, w: f32, h: f32) -> Path {
    let (lo, hi) = bounds(&p);
    p.offset((w - lo[0] - hi[0]) / 2.0, (h - lo[1] - hi[1]) / 2.0)
}

/// Smallest zoom, as a fraction of the size that fills the box.
const ZOOM_MIN: f32 = 0.01;

/// One glyph growing from a speck until it fills a square as wide as its
/// parent, and back; paused along with the pulse.
struct Zoom {
    ch: char,
    playing: bool,
}

impl Widget for Zoom {
    fn style(&self) -> Style {
        Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            aspect_ratio: Some(1.0),
            ..Style::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        let (t, moving) = cx
            .state
            .get::<PulseState>()
            .advance(self.playing, now, ZOOM_SWEEP);
        if moving {
            cx.request_frame();
        }
        cx.fill(r, 14.0, cx.color(Role::Surface));
        let Some(unit) = cx.glyph_path(Font::DEFAULT, self.ch, 1.0) else {
            return;
        };
        let (lo, hi) = bounds(&unit);
        let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
        if !(w > 0.0 && h > 0.0) {
            return;
        }
        // Geometric, so each step looks like the same amount of growth.
        let fit = 0.9 * (r.w / w).min(r.h / h);
        let size = fit * ZOOM_MIN.powf(1.0 - t);
        let Some(p) = cx.glyph_path(Font::DEFAULT, self.ch, size) else {
            return;
        };
        let p = centered(p, r.w, r.h).offset(r.x, r.y);
        cx.path(&p, cx.color(Role::Accent).lerp(Color::hex(CHIPS[4]), t));
    }
}

impl From<Zoom> for Element {
    fn from(w: Zoom) -> Self {
        Element::new(w)
    }
}

thread_local! {
    // A `Shape` is stored for good each time one is made, so make it once.
    static CLOSE: dfui::Shape =
        dfui::Shape::from_bytes(include_bytes!("../../assets/icons/close.path")).unwrap();
}

#[derive(Default)]
struct Settings {
    clicks: u32,
    chip: usize,
    wifi: bool,
    gift: bool,
    volume: f32,
    size: usize,
    range: usize,
    fruit: usize,
    players: f64,
}

/// The simple controls, every one that takes keyboard focus among them;
/// their values are local UI state.
fn controls() -> Element {
    stateful(|s: &Settings, h| {
        let buttons = row([
            button(text("Primary"))
                .on_click(h.with(|ui| ui.clicks += 1))
                .into(),
            button(text("Flat"))
                .flat()
                .color(Role::Track)
                .on_click(h.with(|ui| ui.clicks += 1))
                .into(),
            button(text("Delete"))
                .color(Role::Danger)
                .on_click(h.with(|ui| ui.clicks += 1))
                .into(),
            button(text("Disabled")).enabled(false).into(),
            CLOSE.with(|c| {
                tooltip(
                    icon_button(c).on_click(h.with(|ui| ui.clicks = 0)),
                    "Resets the count",
                )
                .into()
            }),
            text(format!("{} clicks", s.clicks)).into(),
        ])
        .wrap()
        .gap(12.0)
        .align(AlignItems::CENTER);
        let choices = ["All", "Unread", "Starred"].into_iter().enumerate();
        let choices = choices.map(|(i, l)| {
            choice_chip(l, s.chip == i)
                .on_click(h.with(move |ui| ui.chip = i))
                .into()
        });
        let chips = column([
            row(choices).gap(8.0).into(),
            row([
                chip("Label").into(),
                CLOSE.with(|c| icon(c).size(16.0).color(Role::Muted).into()),
                badge(button(text("Inbox")).color(Role::Track), "3").into(),
            ])
            .gap(12.0)
            .align(AlignItems::CENTER)
            .into(),
        ])
        .gap(12.0);
        let switches = column([
            row([
                text("Wi-Fi").into(),
                spacer().grow(1.0).into(),
                toggle(s.wifi)
                    .on_change(h.set(|ui, v| ui.wifi = v))
                    .into(),
            ])
            .align(AlignItems::CENTER)
            .into(),
            row([
                text("Gift wrap").into(),
                spacer().grow(1.0).into(),
                checkbox(s.gift)
                    .on_change(h.set(|ui, v| ui.gift = v))
                    .into(),
            ])
            .align(AlignItems::CENTER)
            .into(),
            row([
                text(format!("Volume {:.0}", s.volume)).width(100.0).into(),
                slider(s.volume, 0.0..=100.0)
                    .on_change(h.set(|ui, v| ui.volume = v))
                    .grow(1.0)
                    .into(),
            ])
            .align(AlignItems::CENTER)
            .into(),
        ])
        .gap(12.0);
        let v = s.volume / 100.0;
        let bars = column([
            progress(v).fill_width().into(),
            stacked_progress([
                (v, Color::hex(CHIPS[3])),
                ((v * 1.6).min(1.0), Color::hex(CHIPS[3]).alpha(0.4)),
            ])
            .fill_width()
            .into(),
            row([
                wait_bar().grow(1.0).into(),
                wait_text("Loading…").into(),
                spinner().into(),
            ])
            .gap(16.0)
            .align(AlignItems::CENTER)
            .into(),
        ])
        .gap(14.0);
        let sizes = ["Small", "Medium", "Large"].into_iter().enumerate();
        let sizes = column(sizes.map(|(i, l)| {
            radio(s.size == i, text(l))
                .on_select(h.with(move |ui| ui.size = i))
                .into()
        }));
        let pickers = row([
            segmented(["Day", "Week", "Month"], s.range)
                .on_change(h.set(|ui, v| ui.range = v))
                .into(),
            dropdown(["Apple", "Pear", "Plum"], s.fruit)
                .on_change(h.set(|ui, v| ui.fruit = v))
                .into(),
        ])
        .wrap()
        .gap(12.0)
        .align(AlignItems::CENTER);
        let number = row([
            number_input(s.players)
                .range(0.0..=16.0)
                .on_change(h.set(|ui, v| ui.players = v))
                .width(96.0)
                .into(),
            text(format!("{} players, 16 at most", s.players)).into(),
        ])
        .gap(12.0)
        .align(AlignItems::CENTER);
        column([
            text("Tab and Shift+Tab move the focus, Enter or Space presses, arrows change sliders and segments.")
                .size(15.0)
                .color(Role::Muted)
                .into(),
            section("Buttons", panel(buttons.into())),
            section("Chips, icon and badge", panel(chips.into())),
            section("Toggle, checkbox and slider", panel(switches.into())),
            section("Progress (follows the volume)", panel(bars.into())),
            section("Radio buttons", panel(sizes.into())),
            section("Segmented and dropdown", panel(pickers.into())),
            section("Number input", panel(number.into())),
        ])
        .gap(16.0)
    })
    .into()
}

/// What opens over the page.
fn popups(ov: Handle<Overlays>) -> Element {
    fn body(title: &str, me: Shown) -> Element {
        column([
            text(title).size(20.0).into(),
            button(text("Close"))
                .on_click(move |cx| me.close(cx))
                .into(),
        ])
        .gap(16.0)
        .into()
    }
    let open = move |label: &str, show: fn(Shown) -> Overlay| -> Element {
        button(text(label))
            .color(Role::Track)
            .on_click(move |cx| ov.show(cx, show))
            .into()
    };
    let panels = row([
        open("Dialog", |me| dialog(body("A dialog", me))),
        open("Drawer", |me| drawer(body("A drawer", me)).into()),
        open("Bottom sheet", |me| {
            bottom_sheet(body("A bottom sheet", me))
        }),
        button(text("Delete…"))
            .color(Role::Danger)
            .on_click(move |cx| {
                let done = move |cx: &mut EventCx| ov.show(cx, |_| snackbar("Deleted"));
                ov.confirm(cx, "Delete it?", "This can't be undone.", "Delete", done);
            })
            .into(),
    ])
    .wrap()
    .gap(8.0);
    let messages = row([
        open("Snackbar", |_| snackbar("Saved")),
        open("With an action", |_| {
            snackbar_action("Archived", "Undo", |_| {})
        }),
        tooltip(
            button(text("Hover me")).color(Role::Track),
            "A tooltip, for a mouse",
        )
        .into(),
    ])
    .wrap()
    .gap(8.0);
    let side = stateful(|&shown: &bool, h| {
        let details = column([
            text("Details").size(20.0).into(),
            button(text("Close"))
                .on_click(h.with(|open| *open = false))
                .into(),
        ])
        .gap(12.0);
        column([
            button(text("Side panel"))
                .color(Role::Track)
                .on_click(h.with(|open| *open = !*open))
                .into(),
            spacer().grow(1.0).into(),
            side_panel(details, 200.0).open(shown).into(),
        ])
        .align(AlignItems::FLEX_START)
        .height(180.0)
    });
    column([
        section("Over the window", panel(panels.into())),
        section("Messages", panel(messages.into())),
        section("Over a part of the page", panel(side.into())),
    ])
    .gap(16.0)
    .into()
}

/// Rounded panel, like the cards.
fn panel(body: Element) -> Element {
    container(body)
        .padding(14.0)
        .bg(Role::Surface)
        .radius(14.0)
        .border(1.0, Role::Divider)
        .into()
}

/// Expanded/collapsed is ephemeral UI state, so it stays local to the card.
fn card(n: u32, root: Handle<Screen>) -> Element {
    stateful(move |&open: &bool, h| {
        let mut body = vec![text(format!("Card {n}")).size(18.0).into()];
        if open {
            body.push(
                text("Rounded box SDF with border and soft shadow. This text lives in local widget state, toggled without an app message.")
                    .size(14.0)
                    .color(Role::Muted)
                    .into(),
            );
        }
        row([
            container(text(n.to_string()).size(20.0).color(Role::OnAccent))
                .bg(Role::Accent)
                .radius(24.0)
                .width(48.0)
                .height(48.0)
                .shrink(0.0)
                .align(AlignItems::CENTER)
                .justify(JustifyContent::CENTER)
                .into(),
            column(body).gap(4.0).grow(1.0).shrink(1.0).into(),
            button(text(if open { "less" } else { "more" }).size(14.0))
                .on_click(h.with(|ui| *ui = !*ui))
                .color(Role::Track)
                .into(),
            remove(n, root),
        ])
        .align(AlignItems::CENTER)
        .gap(14.0)
        .padding(14.0)
        .bg(Role::Surface)
        .radius(14.0)
        .border(1.0, Role::Divider)
        .shadow(Elevation::Low)
    })
    .into()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: dfui_android_glue::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    dfui_android_glue::run(Demo::default(), app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use dfui::{Bench, Event};

    #[test]
    fn pulse_pauses_smoothly_and_resumes_without_jumping() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut s = PulseState::default();
        s.advance(true, at(0), SWEEP);
        let (_, moving) = s.advance(true, at(300), SWEEP);
        assert!(moving);
        let before = s.phase;
        // Pausing glides on for a moment before stopping.
        s.advance(false, at(316), SWEEP);
        let (_, gliding) = s.advance(false, at(332), SWEEP);
        assert!(gliding && s.phase > before);
        let (_, moving) = s.advance(false, at(1000), SWEEP);
        assert!(!moving, "stopped once eased to zero");
        let stopped = s.phase;
        // A long pause adds nothing; resuming starts from rest.
        s.advance(true, at(9000), SWEEP);
        assert_eq!(s.phase, stopped);
        s.advance(true, at(9016), SWEEP);
        assert!(s.phase - stopped < 0.001, "eases back in");
    }

    #[test]
    fn the_switch_turns_the_theme_dark() {
        let mut b = Bench::new(Demo::default(), (800.0, 600.0));
        let (x, y) = (800.0 - 45.0, 40.0);
        for dark in [true, false] {
            b.event(Event::PointerDown { x, y });
            b.event(Event::PointerUp { x, y });
            b.update(|a| assert_eq!(a.theme() == Theme::dark(), dark));
        }
    }

    #[test]
    #[ignore = "needs a GPU; writes target/demo-*.png for eyeballing"]
    fn snapshot() {
        for (tab, name) in PAGES.iter().enumerate() {
            for (dark, look) in [(false, "light"), (true, "dark")] {
                let demo = Demo {
                    dark: Rc::new(Cell::new(dark)),
                    tab,
                    ..Demo::default()
                };
                let img = shot(demo, (412.0, 950.0), 2.0);
                let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target");
                save(img, &format!("{dir}/demo-{name}-{look}.png"));
            }
        }
    }

    #[test]
    #[ignore = "needs a GPU; writes target/rtl-*.png for eyeballing"]
    fn mirrored() {
        for (tab, name) in PAGES.iter().enumerate().take(5) {
            let demo = Demo {
                tab,
                direction: Direction::Rtl,
                ..Demo::default()
            };
            let img = shot(demo, (600.0, 950.0), 1.0);
            let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target");
            save(img, &format!("{dir}/rtl-{name}.png"));
        }
        let demo = Demo {
            tab: 4,
            direction: Direction::Rtl,
            ..Demo::default()
        };
        let mut b = Bench::new(demo, (600.0, 500.0));
        // The Tree segment, now leftmost.
        b.tap(100.0, 149.0);
        b.advance(Duration::from_secs(1));
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target");
        save(b.shot(1.0), &format!("{dir}/rtl-Tree.png"));
    }

    /// `app` once its builders have resolved and animations come to rest.
    fn shot(app: impl App, size: (f32, f32), scale: f32) -> dfui::Pixels {
        let mut b = dfui::Bench::new(app, size);
        b.advance(std::time::Duration::from_secs(2));
        b.shot(scale)
    }

    fn save(p: dfui::Pixels, path: &str) {
        let img = image::RgbaImage::from_raw(p.width, p.height, p.rgba).unwrap();
        img.save(path).unwrap();
    }

    struct Ladder;

    impl App for Ladder {
        fn view(&self) -> Element {
            use dfui::widgets::{Styled, column, text};

            column([10.0, 13.0, 18.0, 32.0, 64.0, 240.0].map(|s| text("Rag&@ %g1").size(s).into()))
                .padding(8.0)
                .into()
        }
    }

    #[test]
    #[ignore = "needs a GPU; writes target/ladder.png"]
    fn ladder() {
        let img = shot(Ladder, (1200.0, 640.0), 1.0);
        save(
            img,
            concat!(env!("CARGO_MANIFEST_DIR"), "/../target/ladder.png"),
        );
    }
}
