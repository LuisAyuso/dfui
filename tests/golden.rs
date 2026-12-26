//! Golden images of each widget, rendered on the GPU of the reference machine.
//! `DFUI_BLESS=1 cargo test --test golden` rewrites them; on a mismatch the
//! actual image and a diff land in `target/golden/`.

use std::path::PathBuf;
use std::time::Duration;

use dfui::anim::Morph;
use dfui::taffy::{AlignItems, AvailableSpace, Size};
use dfui::widgets::{
    Overlay, Scrollbar, Shown, Styled, badge, bottom_sheet, button, checkbox, chip, choice_chip,
    column, container, dialog, drawer, dropdown, heading, icon, icon_button, image, list_row,
    opacity, overlays, page, progress, provide, radio, row, scroll, segmented, side_panel, slider,
    snackbar, spacer, spinner, stacked_progress, stateful, stateful_with, tabs, text, text_input,
    toggle, tooltip, wait_bar, wait_text,
};
use dfui::{
    App, Bench, Bitmap, Color, Direction, EditItem, EditMenu, Element, Event, Filter, Fit, Font,
    Key, MenuLayout, PaintCx, Path, Radii, Radius, Rect, Role, Rounding, Shadow, Shape, Text,
    Theme, Widget, icons,
};
use image::{Rgba, RgbaImage};

const SCALE: f32 = 2.0;

trait Shot {
    fn image(&mut self, scale: f32) -> RgbaImage;
}

impl<A: App> Shot for Bench<A> {
    fn image(&mut self, scale: f32) -> RgbaImage {
        let p = self.shot(scale);
        RgbaImage::from_raw(p.width, p.height, p.rgba).unwrap()
    }
}
/// Per-channel difference a pixel may have before it counts as changed.
const TOLERANCE: u8 = 2;

struct View(fn() -> Element);

impl App for View {
    fn view(&self) -> Element {
        (self.0)()
    }
}

fn bench(view: fn() -> Element, size: (f32, f32)) -> Bench<View> {
    Bench::new(View(view), size)
}

fn padded(e: impl Into<Element>) -> Element {
    column([e.into()]).padding(8.0).into()
}

fn tap(b: &mut Bench<View>, x: f32, y: f32) {
    b.event(Event::PointerDown { x, y });
    b.event(Event::PointerUp { x, y });
}

/// Frames side by side, left to right.
fn strip(frames: &[RgbaImage]) -> RgbaImage {
    let (w, h) = frames[0].dimensions();
    let mut out = RgbaImage::new(w * frames.len() as u32, h);
    for (i, f) in frames.iter().enumerate() {
        image::imageops::replace(&mut out, f, (i as u32 * w) as i64, 0);
    }
    out
}

/// Shots at each of `at`, in ms from now.
fn film(b: &mut Bench<View>, at: &[u64]) -> Vec<RgbaImage> {
    let mut t = 0;
    at.iter()
        .map(|&ms| {
            b.advance(Duration::from_millis(ms - t));
            t = ms;
            b.image(SCALE)
        })
        .collect()
}

fn check(name: &str, actual: &RgbaImage) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("tests/golden").join(format!("{name}.png"));
    if std::env::var_os("DFUI_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        actual.save(&path).unwrap();
        return;
    }
    let golden = image::open(&path)
        .unwrap_or_else(|e| panic!("{name}: {e}; run with DFUI_BLESS=1 to create it"))
        .into_rgba8();
    let out = root.join("target/golden");
    let fail = |why: String| {
        std::fs::create_dir_all(&out).unwrap();
        actual.save(out.join(format!("{name}.actual.png"))).unwrap();
        panic!("{name}: {why}; see target/golden/");
    };
    if golden.dimensions() != actual.dimensions() {
        fail(format!(
            "size {:?}, golden {:?}",
            actual.dimensions(),
            golden.dimensions()
        ));
    }
    let mut diff = RgbaImage::new(golden.width(), golden.height());
    let mut changed = 0;
    for ((g, a), d) in golden.pixels().zip(actual.pixels()).zip(diff.pixels_mut()) {
        let off = g.0.iter().zip(a.0).any(|(&g, a)| g.abs_diff(a) > TOLERANCE);
        *d = if off {
            changed += 1;
            Rgba([255, 0, 0, 255])
        } else {
            // The golden, faded, for context.
            Rgba(g.0.map(|c| 191 + c / 4))
        };
    }
    if changed > 0 {
        std::fs::create_dir_all(&out).unwrap();
        diff.save(out.join(format!("{name}.diff.png"))).unwrap();
        fail(format!("{changed} pixels differ"));
    }
}

#[test]
fn button_states() {
    let mut b = bench(|| padded(button(text("Button"))), (120.0, 56.0));
    let rest = b.image(SCALE);
    b.event(Event::PointerMove { x: 20.0, y: 20.0 });
    b.settle();
    let hover = b.image(SCALE);
    b.event(Event::PointerDown { x: 20.0, y: 20.0 });
    let mut frames = vec![rest, hover];
    // The label morphs toward bold on the way down.
    frames.extend(film(&mut b, &[30]));
    b.settle();
    frames.push(b.image(SCALE));
    b.event(Event::PointerUp { x: 20.0, y: 20.0 });
    frames.extend(film(&mut b, &[30]));
    b.settle();
    frames.push(b.image(SCALE));
    check("button", &strip(&frames));
}

#[test]
fn list_items() {
    fn item(name: &str, value: &str) -> dfui::widgets::Button {
        let cells = [text(name).grow(1.0).into(), text(value).into()];
        button(row(cells)).list_item()
    }
    let view = || {
        column([
            item("Madrid", "12°").into(),
            item("Sevilla", "20°").color(Role::Selected).into(),
        ])
        .padding(8.0)
        .into()
    };
    let mut b = bench(view, (200.0, 110.0));
    let rest = b.image(SCALE);
    b.event(Event::PointerMove { x: 40.0, y: 25.0 });
    b.settle();
    let hover = b.image(SCALE);
    b.event(Event::PointerDown { x: 40.0, y: 25.0 });
    b.settle();
    let pressed = b.image(SCALE);
    check("list_items", &strip(&[rest, hover, pressed]));
}

#[test]
fn text_in_a_short_row() {
    // Wrapped by default; `shrink(0.0)` alone pushes "5 min" out, since the
    // name won't shrink below its longest word; with the name's
    // `max_lines(1)` the name gives way.
    let view = || {
        let line = |name: dfui::widgets::Label, time: dfui::widgets::Label| {
            row([name.grow(1.0).into(), time.into()]).gap(8.0).into()
        };
        let name = || text("Hauptbahnhof Innsbruck");
        column([
            line(name(), text("5 min")),
            line(name(), text("5 min").shrink(0.0)),
            line(name().max_lines(1), text("5 min").shrink(0.0)),
        ])
        .gap(8.0)
        .padding(8.0)
        .into()
    };
    let mut b = bench(view, (170.0, 150.0));
    check("text_in_a_short_row", &b.image(SCALE));
}

#[test]
fn text_just_wider_than_its_width_stays_on_one_line() {
    // "0.0 mm" is a hair over 50 px: it's painted with 1px of slack, so it
    // has to be measured with it too, or its box is two lines tall.
    let view = || {
        let cells = [
            text("Innsbruck").grow(1.0).into(),
            text("0.0 mm").size(13.0).width(50.0).into(),
        ];
        let item = button(row(cells).align(dfui::taffy::AlignItems::CENTER)).list_item();
        scroll(column([item.into()])).padding(8.0).into()
    };
    let mut b = bench(view, (220.0, 60.0));
    check("text_at_its_width", &b.image(SCALE));
}

#[test]
fn table_header_turns_bold_when_sorting() {
    #[derive(Clone)]
    struct Item(u64, &'static str);
    impl dfui::model::Keyed for Item {
        fn key(&self) -> u64 {
            self.0
        }
    }
    let view = || {
        let items = vec![Item(0, "Pear"), Item(1, "Apple"), Item(2, "Fig")];
        let name =
            dfui::widgets::Column::new("Name", |i: &Item| text(i.1)).sort_by(|a, b| a.1.cmp(b.1));
        column([dfui::widgets::table(items, vec![name]).fill().into()])
            .fill()
            .into()
    };
    let mut b = bench(view, (160.0, 130.0));
    let mut frames = vec![b.image(SCALE)];
    // Held, then released: the press's bold carries into the sorted
    // column's, without dipping back to regular in between.
    b.event(Event::PointerDown { x: 30.0, y: 10.0 });
    frames.extend(film(&mut b, &[150]));
    b.event(Event::PointerUp { x: 30.0, y: 10.0 });
    frames.extend(film(&mut b, &[60, 60]));
    b.settle();
    frames.push(b.image(SCALE));
    check("table_sort", &strip(&frames));
}

#[test]
fn table_stripes_and_highlight_follow_sorting() {
    #[derive(Clone)]
    struct Item(u64, &'static str);
    impl dfui::model::Keyed for Item {
        fn key(&self) -> u64 {
            self.0
        }
    }
    let view = || {
        let names = ["Pear", "Apple", "Fig", "Kiwi", "Date"];
        let items: Vec<Item> = (names.iter().enumerate())
            .map(|(i, n)| Item(i as u64, n))
            .collect();
        let name =
            dfui::widgets::Column::new("Name", |i: &Item| text(i.1)).sort_by(|a, b| a.1.cmp(b.1));
        let t = dfui::widgets::table(items, vec![name])
            .striped()
            .highlight(0);
        column([t.fill().into()]).fill().into()
    };
    let mut b = bench(view, (160.0, 260.0));
    let mut frames = vec![b.image(SCALE)];
    tap(&mut b, 30.0, 10.0);
    b.settle();
    frames.push(b.image(SCALE));
    check("table_striped", &strip(&frames));
}

#[test]
fn toggle_off_on() {
    let v = || {
        row([toggle(false).into(), toggle(true).into()])
            .gap(8.0)
            .padding(8.0)
            .into()
    };
    check("toggle", &bench(v, (130.0, 50.0)).image(SCALE));
}

#[test]
fn checkbox_off_on() {
    let v = || {
        row([checkbox(false).into(), checkbox(true).into()])
            .gap(8.0)
            .padding(8.0)
            .into()
    };
    check("checkbox", &bench(v, (70.0, 36.0)).image(SCALE));
}

#[test]
fn side_panel_open() {
    let v = || {
        column([
            text("Hosts").into(),
            side_panel(text("host-7"), 120.0).open(true).into(),
        ])
        .padding(8.0)
        .fill()
        .into()
    };
    let mut b = bench(v, (240.0, 120.0));
    b.settle();
    check("side_panel", &b.image(SCALE));
}

#[test]
fn radios() {
    let v = || {
        column([
            radio(true, text("Selected")).into(),
            radio(false, text("Not selected")).into(),
        ])
        .padding(8.0)
        .into()
    };
    check("radio", &bench(v, (160.0, 90.0)).image(SCALE));
}

#[test]
fn slider_values() {
    let v = || {
        column([
            slider(0.0, 0.0..=1.0).into(),
            slider(0.3, 0.0..=1.0).into(),
            slider(1.0, 0.0..=1.0).into(),
        ])
        .gap(8.0)
        .padding(8.0)
        .into()
    };
    check("slider", &bench(v, (200.0, 130.0)).image(SCALE));
}

#[test]
fn segmented_and_tabs() {
    let v = || {
        column([
            segmented(["Day", "Week", "Month"], 1).into(),
            tabs(["One", "Two", "Three"], 0).into(),
        ])
        .gap(8.0)
        .padding(8.0)
        .into()
    };
    check("segmented", &bench(v, (240.0, 110.0)).image(SCALE));
}

#[test]
fn narrow_tabs_shorten_then_scroll() {
    const LABELS: [&str; 6] = ["Basics", "Controls", "Motion", "Cards", "Async", "Images"];
    let v = || column([tabs(LABELS, 1).into()]).padding(8.0).into();
    // Shortened to fit: the selected tab stays whole.
    let mut frames = vec![bench(v, (316.0, 60.0)).image(SCALE)];
    // Too narrow even shortened: dragged to its end.
    let mut b = bench(v, (180.0, 60.0));
    frames.push(b.image(SCALE));
    b.event(Event::PointerDown { x: 150.0, y: 30.0 });
    b.event(Event::PointerMove { x: 100.0, y: 30.0 });
    b.event(Event::PointerMove { x: 0.0, y: 30.0 });
    b.event(Event::PointerUp { x: 0.0, y: 30.0 });
    b.settle();
    frames.push(b.image(SCALE));
    check("tabs_narrow", &strip(&frames));
}

#[test]
fn list_rows() {
    let v = || {
        let avatar = container(text("A").color(Role::OnAccent))
            .bg(Role::Accent)
            .radius(20.0)
            .width(40.0)
            .height(40.0)
            .align(AlignItems::CENTER)
            .justify(dfui::taffy::JustifyContent::CENTER);
        column([
            list_row("Anna Berger")
                .subtitle("See you at the station at eight, the train leaves at quarter past")
                .leading(avatar)
                .trailing(text("09:41").color(Role::Muted))
                .on_click(|_| {})
                .into(),
            list_row("Wi-Fi").trailing(toggle(true)).into(),
            list_row("A title long enough that it has to be cut short")
                .trailing(text("›").color(Role::Muted))
                .on_click(|_| {})
                .into(),
        ])
        .into()
    };
    let mut b = bench(v, (300.0, 200.0));
    let mut frames = vec![b.image(SCALE)];
    // Held on the last row.
    b.event(Event::PointerDown { x: 100.0, y: 170.0 });
    b.settle();
    frames.push(b.image(SCALE));
    check("list_row", &strip(&frames));
}

#[test]
fn segmented_corners_follow_the_slide() {
    let v = || {
        let s = stateful(|&i: &usize, h| {
            segmented(["Day", "Week", "Month"], i).on_change(h.set(|ui, v| *ui = v))
        });
        padded(s)
    };
    let mut b = bench(v, (240.0, 60.0));
    let mut frames = vec![b.image(SCALE)];
    tap(&mut b, 200.0, 26.0);
    frames.extend(film(&mut b, &[60, 120, 180]));
    b.settle();
    frames.push(b.image(SCALE));
    check("segmented_slide", &strip(&frames));
}

#[test]
fn text_inputs() {
    let v = || {
        column([
            text_input("").placeholder("Placeholder").into(),
            text_input("Typed text").into(),
        ])
        .gap(8.0)
        .padding(8.0)
        .into()
    };
    check("text_input", &bench(v, (220.0, 110.0)).image(SCALE));
}

#[test]
fn edit_menu() {
    let v = || {
        let f = stateful_with(
            || "Copy this word".to_string(),
            |v: &String, h| text_input(v.clone()).on_change(h.set(|ui, v| *ui = v)),
        );
        column([f.into()]).padding_xy(16.0, 72.0).into()
    };
    let mut b = bench(v, (300.0, 140.0));
    b.copy("text");
    b.event(Event::PointerDown { x: 120.0, y: 92.0 });
    b.advance(Duration::from_millis(600));
    b.event(Event::PointerUp { x: 120.0, y: 92.0 });
    check("edit_menu", &b.image(SCALE));
}

/// A text field whose edit menu shows labels, icons or both.
struct Labelled(MenuLayout, Direction);

impl App for Labelled {
    fn view(&self) -> Element {
        let f = stateful_with(
            || "Copy this word".to_string(),
            |v: &String, h| text_input(v.clone()).on_change(h.set(|ui, v| *ui = v)),
        );
        provide(self.1, column([f.into()]).padding_xy(16.0, 72.0)).into()
    }
    fn edit_menu(&self) -> EditMenu {
        EditMenu {
            layout: self.0,
            cut: EditItem::IconText(icons::cut(), "Cut".into()),
            copy: EditItem::Text("Copy".into()),
            select_all: EditItem::IconText(icons::select_all(), "Select all".into()),
            ..EditMenu::default()
        }
    }
}

#[test]
fn edit_menu_labels() {
    let shot = |layout, direction, x: f32| {
        let mut b = Bench::new(Labelled(layout, direction), (360.0, 330.0));
        b.copy("text");
        b.event(Event::PointerDown { x, y: 92.0 });
        b.advance(Duration::from_millis(600));
        b.event(Event::PointerUp { x, y: 92.0 });
        // Hovering lights an item of the column.
        b.event(Event::PointerMove { x, y: 150.0 });
        b.image(SCALE)
    };
    let frames = [
        shot(MenuLayout::Horizontal, Direction::Ltr, 120.0),
        shot(MenuLayout::Vertical, Direction::Ltr, 120.0),
        shot(MenuLayout::Horizontal, Direction::Rtl, 260.0),
        shot(MenuLayout::Vertical, Direction::Rtl, 260.0),
    ];
    check("edit_menu_labels", &strip(&frames));
}

#[test]
fn text_input_composing() {
    let v = || {
        let f = stateful(|v: &String, h| text_input(v.clone()).on_change(h.set(|ui, v| *ui = v)));
        padded(f)
    };
    let mut b = bench(v, (220.0, 60.0));
    tap(&mut b, 100.0, 26.0);
    b.type_text("Typed ");
    b.event(Event::Compose("komp".into()));
    check("text_input_composing", &b.image(SCALE));
}

struct Lines(Direction, &'static str);

impl App for Lines {
    fn view(&self) -> Element {
        let value = self.1;
        let f = stateful_with(
            move || value.to_string(),
            |v: &String, h| {
                text_input(v.clone())
                    .lines(3..=5)
                    .on_change(h.set(|ui, v| *ui = v))
            },
        );
        provide(self.0, column([f.into()]).padding(16.0)).into()
    }
}

/// A selection over wrapped lines, a composition whose caret is inside it, an
/// empty clipboard's dots, and lines right to left.
#[test]
fn text_input_lines() {
    let shot = |direction, value, events: &[Event]| {
        let mut b = Bench::new(Lines(direction, value), (240.0, 170.0));
        b.event(Event::PointerDown { x: 200.0, y: 30.0 });
        b.event(Event::PointerUp { x: 200.0, y: 30.0 });
        for e in events {
            b.event(e.clone());
        }
        b.image(SCALE)
    };
    let (ltr, rtl) = (Direction::Ltr, Direction::Rtl);
    let english = "Wraps at spaces, and in averyveryverylongwordlikethis.\n\nThen more.";
    let arabic = "سطر أول من النص يلتف مع dfui 12 هنا\nثم سطر آخر";
    let all = Event::Key(Key::SelectAll);
    let compose = [
        Event::Compose("komposition".into()),
        Event::ComposeCaret(Some(2..5)),
    ];
    let frames = [
        shot(ltr, english, std::slice::from_ref(&all)),
        shot(ltr, "Typed ", &compose),
        shot(ltr, "Typed", &[Event::ContextMenu { x: 120.0, y: 30.0 }]),
        shot(rtl, arabic, &[all]),
        shot(rtl, arabic, &[]),
    ];
    check("text_input_lines", &strip(&frames));
}

struct Bars(Direction, Scrollbar);

impl App for Bars {
    fn view(&self) -> Element {
        let rows = (1..=12).map(|i| text(format!("Row {i}")).into());
        let cards = (1..=8).map(|i| {
            let c = container(text(format!("{i}"))).padding(16.0).shrink(0.0);
            c.bg(Role::Selected).into()
        });
        let shelf = scroll(row(cards).gap(8.0))
            .horizontal()
            .scrollbar(self.1)
            .shrink(0.0);
        let page = scroll(column(rows).gap(4.0)).scrollbar(self.1).grow(1.0);
        let notes = text_input("One\nTwo\nThree\nFour\nFive")
            .lines(3..=3)
            .scrollbar(self.1)
            .on_change(|_, _| {});
        let page = column([shelf.into(), page.into(), notes.into()])
            .fill()
            .gap(8.0)
            .padding(8.0);
        provide(self.0, page).into()
    }
}

/// Always there; sliding in; there after the wheel, and right to left; at rest.
#[test]
fn scrollbars() {
    let shot = |direction, show, ms: u64| {
        let mut b = Bench::new(Bars(direction, show), (160.0, 280.0));
        for (y, dx, dy) in [(20.0, 60.0, 0.0), (120.0, 0.0, 40.0), (240.0, 0.0, -20.0)] {
            let dx = if direction == Direction::Rtl { -dx } else { dx };
            b.event(Event::Wheel { x: 80.0, y, dx, dy });
        }
        b.paint();
        b.advance(Duration::from_millis(ms));
        b.image(SCALE)
    };
    let (ltr, rtl) = (Direction::Ltr, Direction::Rtl);
    let frames = [
        shot(ltr, Scrollbar::Always, 0),
        shot(ltr, Scrollbar::Auto, 20),
        shot(ltr, Scrollbar::Auto, 400),
        shot(rtl, Scrollbar::Auto, 400),
        shot(ltr, Scrollbar::Auto, 3000),
    ];
    check("scrollbars", &strip(&frames));
}

/// Words longer than the line broken, in a row beside others, and cut.
#[test]
fn long_words_wrap_or_end_in_an_ellipsis() {
    let v = || {
        let url = "Source: https://example.org/a/long/path/without/any/spaces";
        let beside = row([
            text("Link").shrink(0.0).into(),
            text(url).into(),
            text("5 min").shrink(0.0).into(),
        ]);
        let cut = [text(url).max_lines(1).into(), text(url).max_lines(2).into()];
        column(
            [text(url).into(), beside.gap(8.0).into()]
                .into_iter()
                .chain(cut),
        )
        .gap(12.0)
        .padding(8.0)
        .into()
    };
    check("long_words", &bench(v, (290.0, 290.0)).image(SCALE));
}

#[test]
fn progress_bars() {
    let v = || {
        column([
            progress(0.4).into(),
            stacked_progress([(0.7, Color::hex(0x9db7f0)), (0.3, Color::hex(0x3b6fe0))]).into(),
            wait_bar().into(),
            spinner().into(),
        ])
        .gap(12.0)
        .padding(8.0)
        .into()
    };
    let mut b = bench(v, (180.0, 110.0));
    check("progress", &strip(&film(&mut b, &[0, 300, 700])));
}

#[test]
fn disabled_button_is_dimmed() {
    let v = || {
        padded(
            row([
                button(text("On")).into(),
                button(text("Off")).enabled(false).into(),
            ])
            .gap(8.0),
        )
    };
    let mut b = bench(v, (160.0, 60.0));
    check("button_disabled", &b.image(SCALE));
}

fn night() -> Theme {
    Theme {
        background: Color::hex(0x14130f),
        surface: Color::hex(0x24211b),
        ink: Color::hex(0xf4efe2),
        muted: Color::hex(0xb4ab98),
        accent: Color::hex(0xe0b44c),
        on_accent: Color::hex(0x14130f),
        selected: Color::hex(0x3a3528),
        track: Color::hex(0x4a463e),
        outline: Color::hex(0x7a7468),
        divider: Color::hex(0x3a3528),
        inverse: Color::hex(0xf4efe2),
        on_inverse: Color::hex(0x14130f),
        ..Theme::default()
    }
}

#[test]
fn a_theme_restyles_widgets_and_their_content() {
    let v = || {
        let page = container(
            column([
                text("Plain text").into(),
                button(text("Button")).into(),
                toggle(false).into(),
                text_input("Input").into(),
                dropdown(["Apple", "Banana"], 1).into(),
                container(column([text("In a dialog").into()]))
                    .bg(Role::Surface)
                    .content(Role::Ink)
                    .padding(8.0)
                    .into(),
            ])
            .gap(8.0),
        )
        .bg(Role::Background)
        .padding(8.0);
        provide(night(), page).into()
    };
    let mut b = bench(v, (200.0, 300.0));
    check("custom_theme", &b.image(SCALE));
}

#[test]
fn dropdowns_with_a_width_line_up() {
    let v = || {
        let d = |labels: &[&str]| dropdown(labels.to_vec(), 0).width(140.0).into();
        padded(column([d(&["Bus"]), d(&["Regional train", "Bus"])]).gap(8.0))
    };
    let mut b = bench(v, (200.0, 200.0));
    let mut frames = vec![b.image(SCALE)];
    tap(&mut b, 30.0, 70.0);
    b.settle();
    frames.push(b.image(SCALE));
    check("dropdown_width", &strip(&frames));
}

#[test]
fn dropdown_opens() {
    let v = || padded(dropdown(["Apple", "Banana", "Cherry"], 1));
    let mut b = bench(v, (160.0, 196.0));
    let mut frames = vec![b.image(SCALE)];
    tap(&mut b, 20.0, 20.0);
    frames.extend(film(&mut b, &[0, 60, 120]));
    b.settle();
    frames.push(b.image(SCALE));
    check("dropdown", &strip(&frames));
}

#[test]
fn dropdown_flips_above_near_the_bottom() {
    let v = || {
        column([
            spacer().grow(1.0).into(),
            dropdown(["Apple", "Banana", "Cherry"], 1).into(),
        ])
        .padding(8.0)
        .into()
    };
    let mut b = bench(v, (160.0, 196.0));
    tap(&mut b, 20.0, 176.0);
    let mut frames = film(&mut b, &[0, 60, 120]);
    b.settle();
    frames.push(b.image(SCALE));
    check("dropdown_flipped", &strip(&frames));
}

#[test]
fn tooltip_on_hover() {
    let v = || padded(tooltip(button(text("Hover")), "A tip"));
    let mut b = bench(v, (160.0, 100.0));
    b.event(Event::PointerMove { x: 20.0, y: 20.0 });
    b.settle();
    check("tooltip", &b.image(SCALE));
}

/// A button at the top left that shows `open`'s overlay.
fn host(open: fn(Shown) -> Overlay) -> Element {
    overlays(move |ov| {
        column([button(text("Open"))
            .on_click(move |cx| ov.show(cx, open))
            .into()])
        .padding(8.0)
    })
    .into()
}

const PHONE: (f32, f32) = (320.0, 480.0);

/// Opens the host's overlay, then taps at `close`: frames while it slides
/// in, settled, while it slides out, and gone.
fn open_close(view: fn() -> Element, close: (f32, f32)) -> RgbaImage {
    let mut b = bench(view, PHONE);
    tap(&mut b, 20.0, 20.0);
    let mut frames = film(&mut b, &[0, 60, 120]);
    b.settle();
    frames.push(b.image(SCALE));
    tap(&mut b, close.0, close.1);
    frames.extend(film(&mut b, &[60, 120]));
    b.settle();
    frames.push(b.image(SCALE));
    strip(&frames)
}

fn confirm(me: Shown) -> Overlay {
    dialog(
        column([
            text("Delete file?").size(18.0).into(),
            text("This can't be undone.").size(14.0).into(),
            row([
                button(text("Cancel"))
                    .on_click(move |cx| me.close(cx))
                    .into(),
                button(text("Delete"))
                    .on_click(move |cx| me.close(cx))
                    .into(),
            ])
            .gap(8.0)
            .into(),
        ])
        .gap(12.0),
    )
}

#[test]
fn dialog_opens_and_closes() {
    // A tap on the scrim, outside the card.
    check("dialog", &open_close(|| host(confirm), (160.0, 470.0)));
}

#[test]
fn drawer_opens_and_closes() {
    fn menu(_: Shown) -> Overlay {
        drawer(column(["Inbox", "Sent", "Trash"].map(|l| text(l).into())).gap(16.0)).into()
    }
    check("drawer", &open_close(|| host(menu), (310.0, 240.0)));
}

#[test]
fn right_drawer_opens_and_closes() {
    fn filters(_: Shown) -> Overlay {
        drawer(column(["Open now", "Nearby"].map(|l| text(l).into())).gap(16.0))
            .width(200.0)
            .right()
            .into()
    }
    // A tap on the scrim, left of the panel.
    check("drawer_right", &open_close(|| host(filters), (40.0, 240.0)));
}

#[test]
fn bottom_sheet_opens_and_closes() {
    fn sheet(_: Shown) -> Overlay {
        bottom_sheet(column([
            text("Share").size(18.0).into(),
            text("Copy link").into(),
        ]))
    }
    check("bottom_sheet", &open_close(|| host(sheet), (160.0, 100.0)));
}

#[test]
fn snackbar_shows_then_leaves() {
    let mut b = bench(|| host(|_| snackbar("Saved")), PHONE);
    tap(&mut b, 20.0, 20.0);
    let mut frames = film(&mut b, &[0, 120, 500, 4100]);
    b.settle();
    frames.push(b.image(SCALE));
    check("snackbar", &strip(&frames));
}

#[test]
fn page_headers() {
    let back = bench(
        || {
            page(heading("Linie 3"))
                .back(|_| {})
                .child(text("Stops"))
                .into()
        },
        (320.0, 110.0),
    )
    .image(SCALE);
    let menu = bench(
        || {
            page(heading("Innsbruck Bus"))
                .menu(|_| {})
                .action(icon_button(&dfui::icons::close()))
                .into()
        },
        (320.0, 110.0),
    )
    .image(SCALE);
    check("page_headers", &strip(&[back, menu]));
}

#[test]
fn spinner_cycle() {
    let mut b = bench(|| padded(spinner().size(96.0)), (112.0, 112.0));
    let at = [0, 250, 400, 800, 1200, 1350, 1600, 2000, 2150];
    check("spinner", &strip(&film(&mut b, &at)));
}

#[test]
fn italics() {
    let v = || {
        padded(
            column([
                text("Regular").size(24.0).into(),
                text("Italic").font(Font::ITALIC).size(24.0).into(),
                text("Bold italic")
                    .font(Font::BOLD_ITALIC)
                    .size(24.0)
                    .into(),
            ])
            .gap(4.0),
        )
    };
    check("italics", &bench(v, (170.0, 110.0)).image(SCALE));
}

#[test]
fn danger() {
    fn half(t: Theme) -> Element {
        let body = row([
            button(text("Delete")).color(Role::Danger).into(),
            text("Couldn't save").color(Role::Danger).into(),
        ])
        .gap(12.0)
        .align(AlignItems::CENTER);
        provide(t, container(body).bg(Role::Background).padding(12.0)).into()
    }
    let v = || column([half(Theme::default()), half(Theme::dark())]).into();
    check("danger", &bench(v, (240.0, 128.0)).image(SCALE));
}

#[test]
fn corners() {
    let v = || {
        let shadow = Shadow {
            color: Color::BLACK.alpha(0.5),
            offset: (0.0, 2.0),
            blur: 6.0,
        };
        let tile = || container(spacer()).width(56.0).height(40.0).bg(Role::Track);
        let radii = Radii {
            medium: Radius::bottom(14.0),
            ..Radii::default()
        };
        padded(
            row([
                (tile().radius([0.0, 6.0, 12.0, 20.0]).shadow(shadow))
                    .border(2.0, Role::Accent)
                    .into(),
                image(bitmap()).width(40.0).radius(Radius::top(16.0)).into(),
                tile().radius(12.0).into(),
                provide(radii, tile().radius(Rounding::Medium)).into(),
            ])
            .gap(12.0),
        )
    };
    check("corners", &bench(v, (270.0, 60.0)).image(SCALE));
}

#[test]
fn wait_text_wave() {
    let mut b = bench(
        || padded(wait_text("Loading maps…").size(24.0)),
        (240.0, 48.0),
    );
    check("wait_text", &strip(&film(&mut b, &[0, 350, 700, 1050])));
}

/// `chars` regular, halfway to bold, and bold, one row each.
struct Weights(&'static str);

const GLYPH: f32 = 36.0;
const CELL: f32 = 44.0;

impl Widget for Weights {
    fn measure(&self, _: Size<Option<f32>>, _: Size<AvailableSpace>, _: &Text) -> Size<f32> {
        Size {
            width: CELL * self.0.chars().count() as f32,
            height: CELL * 3.0,
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        let r = cx.rect;
        for (i, ch) in self.0.chars().enumerate() {
            let (a, b) = (
                cx.glyph_path(Font::DEFAULT, ch, GLYPH).unwrap(),
                cx.glyph_path(Font::BOLD, ch, GLYPH).unwrap(),
            );
            let m = Morph::new(&a, &b);
            for (row, t) in [0.0, 0.5, 1.0].into_iter().enumerate() {
                let (x, y) = (r.x + CELL * i as f32 + 4.0, r.y + CELL * (row as f32 + 0.8));
                cx.path(&m.at(t).offset(x, y), Color::BLACK);
            }
        }
    }
}

impl App for Weights {
    fn view(&self) -> Element {
        padded(Element::new(Weights(self.0)))
    }
}

#[test]
fn glyph_weights_morph() {
    // A frame's budget of transient curves fits only a few glyphs in three weights.
    let all: Vec<char> = ('a'..='z').chain('A'..='Z').chain('0'..='9').collect();
    let shots: Vec<RgbaImage> = all
        .chunks(6)
        .map(|c| {
            let s: &'static str = c.iter().collect::<String>().leak();
            Bench::new(Weights(s), (CELL * 6.0 + 16.0, CELL * 3.0 + 16.0)).image(SCALE)
        })
        .collect();
    let (w, h) = shots[0].dimensions();
    let rows = shots.len().div_ceil(2) as u32;
    let mut sheet = RgbaImage::from_pixel(w * 2, h * rows, Rgba([255; 4]));
    for (i, s) in shots.iter().enumerate() {
        let (col, row) = (i as u32 % 2, i as u32 / 2);
        image::imageops::replace(&mut sheet, s, (col * w) as i64, (row * h) as i64);
    }
    check("glyph_weights", &sheet);
}

/// A five-pointed star in a 24×24 box.
fn star() -> Shape {
    let points: Vec<_> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 11.0 } else { 4.5 };
            let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
            [12.0 + r * a.cos(), 12.5 + r * a.sin()]
        })
        .collect();
    Shape::new(Path::polygon(&points), Rect::new(0.0, 0.0, 24.0, 24.0))
}

#[test]
fn icon_button_springs_back() {
    let v = || {
        row([
            icon_button(&star())
                .size(32.0)
                .color(Color::hex(0xf5a524))
                .on_click(|_| {})
                .into(),
            icon(&star()).size(12.0).into(),
            icon(&star()).size(48.0).color(Color::hex(0x6b7080)).into(),
        ])
        .gap(8.0)
        .align(dfui::taffy::AlignItems::CENTER)
        .padding(8.0)
        .into()
    };
    let mut b = bench(v, (160.0, 68.0));
    let mut frames = vec![b.image(SCALE)];
    b.event(Event::PointerDown { x: 30.0, y: 34.0 });
    b.settle();
    frames.push(b.image(SCALE));
    b.event(Event::PointerUp { x: 30.0, y: 34.0 });
    // The spring passes the icon's size before settling back.
    frames.extend(film(&mut b, &[60, 160, 280]));
    b.settle();
    frames.push(b.image(SCALE));
    check("icon_button", &strip(&frames));
}

#[test]
fn icon_rotations() {
    let v = || {
        let arrow = |deg: f32| icon(&dfui::icons::back()).rotate(deg).size(32.0).into();
        row([0.0, 45.0, 90.0, 180.0, 270.0].map(arrow))
            .gap(8.0)
            .padding(8.0)
            .into()
    };
    let mut b = bench(v, (216.0, 48.0));
    check("icon_rotations", &b.image(SCALE));
}

#[test]
fn opacity_fades_a_subtree() {
    let v = || {
        let card = |c: u32| {
            column([text("Card").into(), icon(&dfui::icons::close()).into()])
                .padding(8.0)
                .bg(Color::hex(c))
                .radius(8.0)
                .into()
        };
        row([
            card(0xe8eefc),
            opacity(0.4, card(0xe8eefc)).into(),
            opacity(1.0, card(0xffd8a8))
                .from(0.0)
                .ease(std::time::Duration::from_millis(400))
                .into(),
        ])
        .gap(8.0)
        .padding(8.0)
        .into()
    };
    let mut b = bench(v, (220.0, 80.0));
    let frames = film(&mut b, &[0, 100, 200, 400]);
    check("opacity", &strip(&frames));
}

fn rows() -> Element {
    let row = |i: usize| -> Element {
        let bg = if i.is_multiple_of(2) {
            Color::hex(0xe8eefc)
        } else {
            Color::WHITE
        };
        container(text(format!("Row {i}")))
            .bg(bg)
            .padding_xy(12.0, 8.0)
            .into()
    };
    column([scroll(column((1..=30).map(row))).fill().into()])
        .fill()
        .into()
}

#[test]
fn scroll_clamps_when_its_content_shrinks() {
    // Scrolled to the end of 30 rows, then swapped for 3 (e.g. a list of
    // cities for one city's days): the 3 show instead of an empty view.
    let view = || {
        stateful(|short: &bool, h| {
            let n = if *short { 3 } else { 30 };
            let list = (1..=n).map(|i| text(format!("Row {i}")).into());
            column([
                button(text("Swap"))
                    .on_click(h.with(|ui| *ui = true))
                    .into(),
                scroll(column(list).gap(8.0)).fill().into(),
            ])
            .fill()
        })
        .fill()
        .into()
    };
    let mut b = bench(view, (160.0, 200.0));
    b.event(Event::Wheel {
        x: 80.0,
        y: 150.0,
        dx: 0.0,
        dy: 5000.0,
    });
    b.settle();
    tap(&mut b, 30.0, 20.0);
    b.settle();
    check("scroll_shrinks", &b.image(SCALE));
}

#[test]
fn scroll_wheel_and_fling() {
    let mut b = bench(rows, (160.0, 200.0));
    let mut frames = vec![b.image(SCALE)];
    b.event(Event::Wheel {
        x: 80.0,
        y: 100.0,
        dx: 0.0,
        dy: 100.0,
    });
    b.settle();
    frames.push(b.image(SCALE));
    // A quick upward drag, released mid-motion: it keeps going, slowing down.
    b.event(Event::PointerDown { x: 80.0, y: 160.0 });
    for y in [150.0, 130.0, 110.0, 90.0] {
        b.advance(Duration::from_millis(16));
        b.event(Event::PointerMove { x: 80.0, y });
    }
    b.event(Event::PointerUp { x: 80.0, y: 90.0 });
    frames.push(b.image(SCALE));
    frames.extend(film(&mut b, &[150]));
    b.settle();
    frames.push(b.image(SCALE));
    // Wheeling far past the end stops at the last row.
    b.event(Event::Wheel {
        x: 80.0,
        y: 100.0,
        dx: 0.0,
        dy: 5000.0,
    });
    b.settle();
    frames.push(b.image(SCALE));
    check("scroll", &strip(&frames));
}

/// 32×32: a hue gradient, a checker in one corner and a transparent hole.
fn bitmap() -> Bitmap {
    let mut px = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32u32 {
        for x in 0..32u32 {
            let p = if (x as i32 - 22).pow(2) + (y as i32 - 22).pow(2) < 36 {
                [0, 0, 0, 0]
            } else if x < 10 && y < 10 {
                let c = if (x / 2 + y / 2) % 2 == 0 { 20 } else { 235 };
                [c, c, c, 255]
            } else {
                [(x * 8) as u8, (y * 8) as u8, 160, 255]
            };
            px.extend(p);
        }
    }
    Bitmap::from_rgba8(32, 32, px)
}

#[test]
fn images_scaled_rounded_tinted() {
    // Over a colored backdrop, so the hole and the fade show what's under them.
    let v = || {
        row([
            image(bitmap()).into(),
            image(bitmap()).width(96.0).radius(16.0).into(),
            image(bitmap())
                .width(64.0)
                .tint(Color::WHITE.alpha(0.5))
                .into(),
        ])
        .gap(8.0)
        .padding(8.0)
        .align(dfui::taffy::AlignItems::FLEX_START)
        .bg(Color::hex(0xf5a524))
        .into()
    };
    check("image", &bench(v, (232.0, 112.0)).image(SCALE));
}

#[test]
fn images_fit_anchored_cropped_nearest() {
    // A 2:1 strip of the bitmap in square boxes, over a backdrop that shows
    // what each fit leaves empty; then the checker corner blown up.
    let v = || {
        let strip = Rect::new(0.0, 8.0, 32.0, 16.0);
        let tile = |fit: Fit| {
            image(bitmap())
                .crop(strip)
                .fit(fit)
                .width(48.0)
                .height(48.0)
        };
        row([
            tile(Fit::Fill).into(),
            tile(Fit::Contain).into(),
            tile(Fit::Cover).into(),
            tile(Fit::Cover).anchor(0.0, 0.0).radius(12.0).into(),
            tile(Fit::Height).anchor(1.0, 0.5).into(),
            image(bitmap())
                .crop(Rect::new(0.0, 0.0, 10.0, 10.0))
                .filter(Filter::Nearest)
                .width(48.0)
                .into(),
        ])
        .gap(8.0)
        .padding(8.0)
        .bg(Color::hex(0xf5a524))
        .into()
    };
    check("image_fit", &bench(v, (344.0, 64.0)).image(SCALE));
}

#[test]
fn chips_and_badges() {
    let v = || {
        padded(
            row([
                chip("Block").into(),
                choice_chip("Dodge", true).into(),
                choice_chip("Guard", false).into(),
                choice_chip("Off", false).enabled(false).into(),
                badge(button(text("Team")), "3").into(),
                badge(button(text("Log")), "128").into(),
            ])
            .gap(10.0)
            .align(dfui::taffy::AlignItems::CENTER),
        )
    };
    check("chips", &bench(v, (440.0, 64.0)).image(SCALE));
}

#[test]
fn stateful_with_starts_from_its_value() {
    struct Form(u32);
    let v = || {
        padded(stateful_with(
            || Form(41),
            |f: &Form, h| button(text(format!("{}", f.0))).on_click(h.with(|ui| ui.0 += 1)),
        ))
    };
    let mut b = bench(v, (120.0, 56.0));
    let mut frames = vec![b.image(SCALE)];
    tap(&mut b, 40.0, 24.0);
    b.settle();
    frames.push(b.image(SCALE));
    check("stateful_with", &strip(&frames));
}

#[test]
fn confirm_runs_on_ok_only() {
    let v = || -> Element {
        overlays(|ov| {
            stateful(move |n: &u32, h| {
                button(text(format!("Deleted {n}"))).on_click(move |cx| {
                    let done = h.with(|ui| *ui += 1);
                    ov.confirm(
                        cx,
                        "Delete it?",
                        "This can't be undone.",
                        "Delete",
                        "Cancel",
                        done,
                    );
                })
            })
        })
        .into()
    };
    let mut b = bench(v, (280.0, 240.0));
    let mut frames = Vec::new();
    // Cancel, then the confirming button.
    for (x, y) in [(95.0, 150.0), (190.0, 150.0)] {
        tap(&mut b, 20.0, 20.0);
        b.settle();
        frames.push(b.image(SCALE));
        tap(&mut b, x, y);
        b.settle();
        frames.push(b.image(SCALE));
    }
    check("confirm", &strip(&frames));
}

#[test]
fn snapshot_shows_resolved_builders() {
    struct Late;
    impl dfui::App for Late {
        fn view(&self) -> Element {
            dfui::widgets::future_builder(
                (),
                |_| async {
                    dfui::sleep(Duration::from_millis(500)).await;
                    Color::hex(0xff0000)
                },
                |s| {
                    let c = s.data.unwrap_or(Color::hex(0x0000ff));
                    column([]).width(10.0).height(10.0).bg(c)
                },
            )
            .into()
        }
    }
    let mut b = Bench::new(Late, (10.0, 10.0));
    b.advance(Duration::from_secs(2));
    let p = b.shot(1.0);
    assert_eq!(&p.rgba[(5 * 10 + 5) * 4..][..3], &[255, 0, 0]);
}
