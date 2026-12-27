//! Draws in the editor with the pointer, and compares what it shows with the
//! code it exports. `COMPOSER_SHOTS=<dir>` keeps the pictures.

use std::path::Path;
use std::time::Duration;

use dfui::widgets::Store;
use dfui::{App, Bench, Element, Event, Key, Pixels, Role, Theme};
use dfui_composer::Composer;
use dfui_composer::doc::{Caption, Dash, Document, Kind, Outline, Paint};
use dfui_composer::editor::{Editor, Part, Tool, View};
use dfui_composer::export::export;

#[path = "../examples/ticket/ticket.rs"]
mod ticket;
use ticket::Ticket;

const DOC: &str = include_str!("../examples/ticket/ticket.json");
const WINDOW: (f32, f32) = (1280.0, 820.0);

struct Rig(Bench<Composer>, Store<Editor>);

impl Rig {
    fn new(doc: Document) -> Rig {
        let store = Store::new(Editor::new(doc, None));
        Rig(Bench::new(Composer(store.clone()), WINDOW), store)
    }
    /// A document point on screen.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let [x, y] = self.1.lock().view().to_screen([x, y]);
        (x, y)
    }
    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.0.drag(from, to, Duration::from_millis(100));
        // The next press isn't this one's double click.
        self.0.advance(Duration::from_millis(400));
    }
    fn tap(&mut self, (x, y): (f32, f32)) {
        self.0.tap(x, y);
        self.0.advance(Duration::from_millis(400));
    }
    fn double(&mut self, (x, y): (f32, f32)) {
        self.0.tap(x, y);
        self.0.tap(x, y);
        self.0.advance(Duration::from_millis(400));
    }
    fn shape(&self) -> Outline {
        self.1.lock().shape().expect("a shape is selected").clone()
    }
}

/// The first palette tile's middle; the others follow three in a row.
fn tile(i: usize) -> (f32, f32) {
    let step = (66.0, 56.0);
    (
        42.0 + (i % 3) as f32 * step.0,
        96.0 + (i / 3) as f32 * step.1,
    )
}

#[test]
fn a_shape_is_dropped_bent_split_and_undone() {
    let mut r = Rig::new(Document::new());
    let drop = r.at(180.0, 200.0);
    r.drag(tile(0), drop);
    let placed = r.shape();
    assert_eq!(placed.nodes[0].at, [100.0, 152.0], "centered, on the grid");

    // The top side's middle, pulled up.
    let (from, to) = (r.at(180.0, 152.0), r.at(180.0, 112.0));
    r.drag(from, to);
    let bent = r.shape();
    let bend = bent.nodes[0].bend.expect("the top side is bent");
    assert!(
        (bend[0] - 180.0).abs() < 1.0 && (bend[1] - 72.0).abs() < 1.0,
        "{bend:?}"
    );

    let on = r.at(260.0, 185.0);
    r.double(on);
    assert_eq!(
        r.shape().nodes.len(),
        5,
        "a double click on a side adds a node"
    );
    let added = r.shape().nodes[2].at;
    let (from, to) = (r.at(added[0], added[1]), r.at(300.0, 184.0));
    r.drag(from, to);
    assert_eq!(r.shape().nodes[2].at, [300.0, 184.0]);
    let on = r.at(300.0, 184.0);
    r.double(on);
    assert_eq!(r.shape().nodes.len(), 4, "and one on a node removes it");

    for _ in 0..3 {
        r.0.key(Key::Command('z'));
    }
    assert_eq!(r.shape(), bent);
    r.0.key(Key::Command('z'));
    assert_eq!(r.shape(), placed);
}

#[test]
fn shift_clicks_pick_the_corners_to_round_and_to_drag() {
    let mut r = Rig::new(Document::new());
    let drop = r.at(180.0, 200.0);
    r.drag(tile(0), drop);
    // The top corners; the second as a Shift-click would.
    let left = r.at(100.0, 152.0);
    r.tap(left);
    r.1.update(|e| {
        e.toggle_node(1);
        e.round(false, 20.0);
    });
    let radii = r.shape().nodes.iter().map(|n| n.round).collect::<Vec<_>>();
    assert_eq!(radii, [20.0, 20.0, 0.0, 0.0]);
    let to = r.at(100.0, 120.0);
    r.drag(left, to);
    let tops = r.shape().nodes[..2]
        .iter()
        .map(|n| n.at)
        .collect::<Vec<_>>();
    assert_eq!(tops, [[100.0, 120.0], [260.0, 120.0]], "both moved");
    let at = r.at(100.0, 120.0);
    r.tap(at);
    assert_eq!(r.1.lock().nodes(), [0], "a click picks one alone");
    let edge = r.shape().drawn();
    let code = export(&r.1.lock().doc);
    assert!(code.contains(&format!("[Quad; {}]", edge.len())));
}

#[test]
fn a_new_drawing_asks_before_it_drops_changes() {
    let mut r = Rig::new(Document::new());
    r.1.update(|e| e.add(Part::Star, None));
    r.0.key(Key::Command('n'));
    r.0.settle();
    assert!(r.1.lock().dirty(), "asks first");
    r.0.event(Event::Back);
    r.0.settle();
    assert!(r.1.lock().dirty(), "Escape keeps the drawing");
    r.0.key(Key::Command('z'));
    r.0.key(Key::Command('n'));
    r.0.settle();
    let e = r.1.lock();
    assert!(
        e.doc == Document::new() && !e.can_undo().1,
        "nothing to lose"
    );
}

#[test]
fn the_menus_follow_the_pointer_and_run_commands() {
    let mut r = Rig::new(Document::new());
    r.1.update(|e| e.add(Part::Star, None));
    let (file, edit) = ((25.0, 17.0), (62.0, 17.0));
    let first = (100.0, 52.0);
    r.tap(file);
    r.0.event(Event::Back);
    r.0.settle();
    assert!(r.1.lock().selected.is_some(), "Escape closes only the menu");
    r.tap(file);
    r.0.hover(edit.0, edit.1);
    r.0.settle();
    r.tap(first);
    assert!(!r.1.lock().dirty(), "Edit, Undo");
    r.tap(first);
    assert!(!r.1.lock().can_undo().0, "closed after it");
}

#[test]
fn components_drop_into_the_chosen_layer_and_move() {
    let mut r = Rig::new(Document::new());
    r.1.update(|e| e.layer = 1);
    let drop = r.at(100.0, 300.0);
    r.drag(tile(5), drop);
    let (from, to) = (r.at(100.0, 300.0), r.at(161.0, 333.0));
    r.drag(from, to);
    let e = r.1.lock();
    let item = &e.doc.layers[0].items[0];
    assert!(matches!(item.kind, Kind::Text(_)));
    let b = item.bounds();
    assert_eq!((b.x, b.y), (80.0, 320.0), "on the grid, or a guide");
}

#[test]
fn the_pen_draws_by_clicks_and_escape_puts_it_down() {
    let mut r = Rig::new(Document::new());
    r.0.key(Key::Char('p'));
    for p in [(40.0, 40.0), (200.0, 60.0), (120.0, 200.0)] {
        let p = r.at(p.0, p.1);
        r.tap(p);
    }
    r.0.event(Event::Back);
    let s = r.shape();
    assert_eq!((s.nodes.len(), s.closed), (3, false));
    assert_eq!(r.1.lock().tool, Tool::Select);
}

#[test]
fn a_locked_layer_keeps_its_items_where_they_are() {
    let mut r = Rig::new(Document::from_json(DOC).unwrap());
    r.1.update(|e| e.doc.layers.iter_mut().for_each(|l| l.locked = true));
    let before = r.1.lock().doc.clone();
    let (from, to) = (r.at(60.0, 380.0), r.at(90.0, 300.0));
    r.drag(from, to);
    let e = r.1.lock();
    assert!(e.doc == before && e.selected.is_none());
}

#[test]
fn the_ticket_reads_back_and_its_code_is_up_to_date() {
    let doc = Document::from_json(DOC).unwrap();
    assert_eq!(Document::from_json(&doc.to_json()).unwrap(), doc);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ticket/ticket.rs");
    let now = export(&doc);
    if std::env::var_os("DFUI_BLESS").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let was = std::fs::read_to_string(path).unwrap();
    assert!(was == now, "DFUI_BLESS=1 writes ticket.rs again");
}

struct Page(fn() -> Element);

impl App for Page {
    fn view(&self) -> Element {
        (self.0)()
    }
    fn theme(&self) -> Theme {
        Theme::default()
    }
}

fn keep(name: &str, p: &Pixels) {
    if let Some(dir) = std::env::var_os("COMPOSER_SHOTS") {
        let path = Path::new(&dir).join(format!("{name}.png"));
        image::save_buffer(path, &p.rgba, p.width, p.height, image::ColorType::Rgba8).unwrap();
    }
}

#[test]
#[ignore = "needs a GPU"]
fn the_editor_shows_what_the_code_draws() {
    let mut doc = Document::from_json(DOC).unwrap();
    // What the app fills in looks different on purpose.
    for l in &mut doc.layers {
        l.items
            .retain(|i| !matches!(i.kind, Kind::Image(_) | Kind::Slot(_)));
    }
    let mut r = Rig::new(doc);
    let (x, y) = (500.0, 100.0);
    r.1.update(|e| e.view = Some(View { zoom: 1.0, x, y }));
    let edited = r.0.shot(1.0);
    keep("edited", &edited);
    let mut b = Bench::new(Page(|| Ticket::default().view()), Ticket::SIZE);
    let exported = b.shot(1.0);
    keep("exported", &exported);
    let (w, h) = (exported.width as usize, exported.height as usize);
    let pixel = |p: &Pixels, x: usize, y: usize| {
        let i = 4 * (y * p.width as usize + x);
        [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2]]
    };
    let mut off: Vec<(usize, usize)> = Vec::new();
    for (i, j) in (0..h).flat_map(|j| (0..w).map(move |i| (i, j))) {
        // The picture is a gray box there.
        if (30..126).contains(&i) && (322..446).contains(&j) {
            continue;
        }
        // Some laptop GPUs leave a gray speck in the window's last corner.
        if i + 3 > w && j + 3 > h {
            continue;
        }
        let a = pixel(&edited, x as usize + i, y as usize + j);
        let b = pixel(&exported, i, j);
        if a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 3) {
            off.push((i, j));
        }
    }
    assert!(
        off.is_empty(),
        "{} pixels differ, first {:?}, last {:?}",
        off.len(),
        off.first(),
        off.last()
    );
}

#[test]
#[ignore = "needs a GPU"]
fn pictures_of_the_editor() {
    let mut r = Rig::new(Document::from_json(DOC).unwrap());
    r.0.paint();
    keep("start", &r.0.shot(1.0));
    r.1.update(|e| e.select(e.doc.layers[1].items.first().map(|i| i.id)));
    r.0.settle();
    keep("arc", &r.0.shot(1.0));
    r.1.update(|e| {
        e.select(e.doc.layers[0].items.get(1).map(|i| i.id));
        e.pick_node(Some(3));
        e.toggle_node(4);
        e.round(false, 24.0);
        e.edit_shape("line", |s| {
            let mut l = dfui_composer::doc::Line::new(s.fill.unwrap(), 4.0);
            l.style = Dash::Dashed;
            s.line = Some(l);
        });
        e.dark = true;
    });
    r.0.settle();
    keep("wave", &r.0.shot(1.0));
    r.1.update(|e| {
        e.dark = false;
        e.select(e.doc.layers[2].items.get(2).map(|i| i.id));
    });
    r.0.event(Event::PointerDown {
        x: tile(3).0,
        y: tile(3).1,
    });
    r.0.event(Event::PointerMove { x: 600.0, y: 420.0 });
    r.0.settle();
    keep("drop", &r.0.shot(1.0));

    // The ticket's own picture, a little off, under the ticket.
    let shot = std::env::temp_dir().join(format!("composer-{}.png", std::process::id()));
    let p = Bench::new(Page(|| Ticket::default().view()), Ticket::SIZE).shot(2.0);
    image::save_buffer(&shot, &p.rgba, p.width, p.height, image::ColorType::Rgba8).unwrap();
    let mut r = Rig::new(Document::from_json(DOC).unwrap());
    r.1.update(|e| {
        e.refer(shot.clone());
        e.edit_reference("x", |r| r.frame.x += 12.0);
    });
    r.0.settle();
    let solid = r.0.shot(1.0);
    keep("reference", &solid);
    r.0.key(Key::Char('t'));
    r.0.settle();
    let faded = r.0.shot(1.0);
    keep("faded", &faded);
    assert!(solid.rgba != faded.rgba);
    std::fs::remove_file(shot).unwrap();

    let mut r = Rig::new(Document::new());
    r.1.update(|e| {
        e.add(Part::Star, Some([180.0, 360.0]));
        e.round(true, 8.0);
        e.add(Part::Rectangle, Some([180.0, 160.0]));
        e.toggle_node(0);
        e.toggle_node(2);
        e.round(false, 40.0);
    });
    r.0.settle();
    let plain = r.0.shot(1.0);
    r.1.update(|e| {
        e.edit_shape("caption", |s| {
            let mut t = Caption::new(Paint::role(Role::Ink));
            t.text = "all the way around the corner".into();
            s.text = Some(t);
        });
    });
    r.0.settle();
    assert!(plain.rgba != r.0.shot(1.0).rgba);
    keep("round", &r.0.shot(1.0));
    r.tap((25.0, 17.0));
    keep("menu", &r.0.shot(2.0));
}
