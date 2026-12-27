//! What surrounds the stage: toolbar, palette, layers and the inspector.

use dfui::path::{Point, Stroke, flatten};
use dfui::taffy::{AlignItems, AvailableSpace, Dimension, JustifyContent, Size, Style};
use dfui::widgets::{
    Container, Segmented, Store, Styled, TextInput, button, checkbox, column, container,
    number_input, row, scroll, segmented, slider, spacer, stateful, text, text_input,
};
use dfui::{
    Element, Event, EventCx, Font, PaintCx, Path, Rect, Role, Rounding, Text, TextSize, Widget,
};

use crate::doc::{
    Align, Caption, Dash, Document, Frame, Ink, Item, Kind, Line, Outline, Paint, ROLES,
};
use crate::editor::{Editor, PARTS, Part, Spot, Tool, View};
use crate::files::Files;
use crate::menu::{Entry, command};
use crate::{CONTROL, export, menu, stage};

type Ed = Store<Editor>;

fn small(s: impl Into<String>) -> dfui::widgets::Label {
    text(s).size(TextSize::Label)
}

fn title(s: &str) -> Element {
    text(s).font(Font::BOLD).size(TextSize::Label).into()
}

fn input(value: impl Into<String>) -> TextInput {
    text_input(value).padding_xy(8.0, 4.0).min_height(CONTROL)
}

fn choice<const N: usize>(labels: [&str; N], selected: usize) -> Segmented {
    segmented(labels, selected).padding(2.0).height(CONTROL)
}

fn action(s: &str, on: bool, f: impl Fn(&mut EventCx) + 'static) -> Element {
    button(small(s))
        .flat()
        .color(Role::Selected)
        .padding_xy(8.0, 3.0)
        .min_height(CONTROL)
        .enabled(on)
        .on_click(f)
        .into()
}

pub fn toolbar(s: &Ed, files: &Files, e: &Editor) -> Element {
    let file = e.path.as_deref().and_then(|p| p.file_name());
    let file = file.map_or("Untitled".into(), |f| f.to_string_lossy());
    let name = format!("{file}{}", if e.dirty() { " •" } else { "" });
    row([
        menu::bar(menus(s, files, e)),
        spacer().grow(1.0).into(),
        text(name).color(Role::Muted).max_lines(1).into(),
        spacer().grow(1.0).into(),
        choice(["Select", "Pen"], usize::from(e.tool == Tool::Pen))
            .width(130.0)
            .on_change(s.set(|e, i| match i {
                0 => e.finish(),
                _ => {
                    e.select(None);
                    e.tool = Tool::Pen;
                }
            }))
            .into(),
    ])
    .gap(8.0)
    .align(AlignItems::CENTER)
    .padding_xy(8.0, 4.0)
    .bg(Role::Surface)
    .into()
}

fn menus(s: &Ed, files: &Files, e: &Editor) -> Vec<(&'static str, Vec<Entry>)> {
    let (undo, redo) = e.can_undo();
    let picked = e.selected.is_some();
    let file = |f: fn(&Files, &mut EventCx)| {
        let files = files.clone();
        move |cx: &mut EventCx| f(&files, cx)
    };
    let copy = s.clone();
    let copy = move |cx: &mut EventCx| {
        let code = export::export(&copy.lock().doc);
        cx.copy(code);
        copy.update(|e| e.message = "Copied the Rust module".into());
    };
    vec![
        (
            "File",
            vec![
                command("New", "Ctrl+N", file(Files::new_drawing)).into(),
                command("Open…", "Ctrl+O", file(Files::open))
                    .enabled(!e.picking)
                    .into(),
                Entry::Line,
                command("Save", "Ctrl+S", file(|f, _| f.save()))
                    .enabled(!e.picking)
                    .into(),
                command("Save as…", "Ctrl+Shift+S", file(|f, _| f.save_as()))
                    .enabled(!e.picking)
                    .into(),
                command("Copy Rust code", "", copy).into(),
                Entry::Line,
                command("Reference image…", "", file(|f, _| f.refer()))
                    .enabled(!e.picking)
                    .into(),
                Entry::Line,
                command("Quit", "Ctrl+Q", file(Files::quit)).into(),
            ],
        ),
        (
            "Edit",
            vec![
                command("Undo", "Ctrl+Z", s.with(Editor::undo))
                    .enabled(undo)
                    .into(),
                command("Redo", "Ctrl+Shift+Z", s.with(Editor::redo))
                    .enabled(redo)
                    .into(),
                Entry::Line,
                command("Duplicate", "Ctrl+D", s.with(Editor::duplicate))
                    .enabled(picked)
                    .into(),
                command("Delete", "Del", s.with(Editor::delete))
                    .enabled(picked)
                    .into(),
            ],
        ),
        (
            "View",
            vec![
                command("Fit page", "0", s.with(|e| e.view = None))
                    .enabled(e.view.is_some())
                    .into(),
                Entry::Line,
                command(
                    "Reference image",
                    "R",
                    s.with(|e| e.unreferenced = !e.unreferenced),
                )
                .enabled(e.doc.reference.is_some())
                .checked(e.doc.reference.is_some() && !e.unreferenced)
                .into(),
                command(
                    "See-through components",
                    "T",
                    s.with(|e| e.faded = !e.faded),
                )
                .checked(e.faded)
                .into(),
                command("Snap to grid and guides", "", s.with(|e| e.snap = !e.snap))
                    .checked(e.snap)
                    .into(),
                command("Dark theme", "", s.with(|e| e.dark = !e.dark))
                    .checked(e.dark)
                    .into(),
            ],
        ),
    ]
}

pub fn status(e: &Editor) -> Element {
    let hint = match (e.tool, e.item().map(|i| i.shape().is_some())) {
        _ if !e.message.is_empty() => e.message.as_str(),
        (Tool::Pen, _) => {
            "Click to add points, on the first one to close the shape. Enter or Escape to finish."
        }
        (_, Some(true)) => {
            "Drag squares to move points, circles to bend. Double-click to add or remove a point, Shift-click to select several."
        }
        (_, Some(false)) => "Drag to move, handles to resize; Shift keeps the axis or proportions.",
        _ => "Drag parts onto the page. Wheel to pan, Ctrl+wheel to zoom.",
    };
    container(small(hint).color(Role::Muted).max_lines(1))
        .padding_xy(12.0, 4.0)
        .bg(Role::Surface)
        .into()
}

pub fn left(s: &Ed, e: &Editor) -> Element {
    let tiles = PARTS.map(|part| {
        Element::new(Tile {
            part,
            store: s.clone(),
        })
    });
    let layers = LayerList {
        rows: rows(&e.doc),
        store: s.clone(),
    };
    column([
        title("Parts"),
        row(tiles).wrap().gap(6.0).into(),
        row([
            title("Layers"),
            spacer().grow(1.0).into(),
            action("Add", true, s.with(Editor::add_layer)),
            action(
                "Delete",
                e.doc.layers.len() > 1,
                s.with(Editor::delete_layer),
            ),
        ])
        .gap(6.0)
        .align(AlignItems::CENTER)
        .into(),
        scroll(Element::new(layers)).fill().into(),
    ])
    .gap(8.0)
    .padding(12.0)
    .width(216.0)
    .shrink(0.0)
    .bg(Role::Surface)
    .into()
}

/// A palette entry: tap to add it, or drag it onto the page.
struct Tile {
    part: Part,
    store: Ed,
}

impl Widget for Tile {
    fn style(&self) -> Style {
        Style {
            size: Size {
                width: Dimension::length(60.0),
                height: Dimension::length(50.0),
            },
            ..Style::default()
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        let r = cx.rect;
        cx.fill_bordered(
            r,
            Rounding::Medium,
            cx.theme.background,
            1.0,
            cx.theme.divider,
        );
        let (w, h) = self.part.size();
        let k = (30.0 / w).min(22.0 / h.max(1.0));
        let (w, h) = (w * k, h * k);
        let at = Rect::new(r.x + (r.w - w) / 2.0, r.y + 18.0 - h / 2.0, w, h);
        sketch(cx, self.part, at);
        let l = cx.measure(self.part.name(), Font::DEFAULT, 11.0, None);
        let at = (r.x + (r.w - l.width) / 2.0, r.y + 34.0);
        cx.text(
            self.part.name(),
            Font::DEFAULT,
            11.0,
            cx.theme.ink,
            None,
            at,
        );
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let part = self.part;
        match *ev {
            Event::PointerDown { x, y } if cx.hit(x, y) => {
                *cx.state.get() = Some([x, y]);
                cx.capture();
            }
            Event::PointerMove { x, y } => {
                let Some(down) = *cx.state.get::<Option<Point>>() else {
                    return;
                };
                self.store.update(|e| {
                    let far = crate::doc::distance(down, [x, y]) > 5.0;
                    if far || e.ghost.is_some() {
                        e.ghost = Some((part, [x, y]));
                    }
                });
            }
            Event::PointerUp { x, y } => {
                if cx.state.get::<Option<Point>>().take().is_none() {
                    return;
                }
                self.store.update(|e| match e.ghost.take() {
                    None => e.add(part, None),
                    Some(_) if e.stage.contains(x, y) => {
                        let at = e.view().to_doc([x, y]);
                        e.add(part, Some(at));
                    }
                    Some(_) => {}
                });
            }
            Event::Cancel if cx.state.get::<Option<Point>>().take().is_some() => {
                self.store.update(|e| e.ghost = None);
            }
            _ => {}
        }
    }
}

/// `part` as a small picture in `r`.
fn sketch(cx: &mut PaintCx, part: Part, r: Rect) {
    let (ink, line) = (cx.theme.ink, Stroke::new(1.5));
    let glyph = |cx: &mut PaintCx, s: &str, size: f32| {
        let l = cx.measure(s, Font::BOLD, size, None);
        let at = (r.x + (r.w - l.width) / 2.0, r.y + (r.h - l.height) / 2.0);
        cx.text(s, Font::BOLD, size, ink, None, at);
    };
    match part.kind(r) {
        Kind::Shape(s) => cx.path(&Path::outline(&s.quads(), line, &[]), ink),
        Kind::Text(_) => glyph(cx, "T", 22.0),
        Kind::Button(_) => {
            let r = Rect::new(r.x, r.y - 2.0, r.w, r.h + 4.0);
            cx.fill(r, 5.0, cx.theme.accent);
        }
        Kind::Image(_) => {
            cx.fill_bordered(r, 3.0, cx.theme.track, 1.5, ink);
            let (x, y) = (r.x, r.y + r.h);
            let hill = [
                [x + 4.0, y - 4.0],
                [x + 13.0, y - 15.0],
                [x + 22.0, y - 4.0],
            ];
            cx.path(&Path::polygon(&hill), ink);
        }
        Kind::Slot(_) => {
            let edges = [
                [r.x, r.y],
                [r.x + r.w, r.y],
                [r.x + r.w, r.y + r.h],
                [r.x, r.y + r.h],
                [r.x, r.y],
            ];
            let quads: Vec<_> = edges
                .windows(2)
                .map(|w| [w[0], crate::doc::lerp(w[0], w[1], 0.5), w[1]])
                .collect();
            cx.path(&Path::outline(&quads, line, &[4.0, 3.0]), ink);
        }
    }
}

/// Paints the part being dragged from the palette under the pointer.
pub fn ghost(cx: &mut PaintCx, e: &Editor) {
    let Some((part, p)) = e.ghost else { return };
    let (w, h) = part.size();
    let r = Rect::new(-w / 2.0, -h / 2.0, w, h);
    let item = Item {
        id: 0,
        name: part.name().into(),
        kind: part.kind(r),
    };
    let v = View {
        zoom: e.zoom(),
        x: p[0],
        y: p[1],
    };
    let around = Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
    stage::draw(cx, &item, v, around);
}

/// A line of the layer list; the topmost layer comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Layer(usize),
    Item(usize, usize),
}

fn rows(doc: &Document) -> Vec<Row> {
    let layers = doc.layers.iter().enumerate().rev();
    layers
        .flat_map(|(l, layer)| {
            let items = (0..layer.items.len()).rev().map(move |i| Row::Item(l, i));
            std::iter::once(Row::Layer(l)).chain(items)
        })
        .collect()
}

const ROW: f32 = 24.0;
/// Width of the lock and of the eye at a layer's end.
const CELL: f32 = 24.0;

/// The layers with their items: tap to select, drag to reorder or to move
/// into another layer.
struct LayerList {
    rows: Vec<Row>,
    store: Ed,
}

#[derive(Default)]
struct ListState {
    /// Id of the pressed item or layer, whether it's a layer, and where.
    pressed: Option<(u64, bool, Point)>,
    /// Where it would land and the y of that gap, once it is dragged.
    spot: Option<(Spot, f32)>,
}

impl LayerList {
    /// Where something dragged to `y` below the list's top lands, and the y
    /// of that gap.
    fn spot(&self, y: f32, layer: bool) -> (Spot, f32) {
        let n = self.rows.len();
        let i = ((y / ROW).max(0.0) as usize).min(n - 1);
        let upper = y < (i as f32 + 0.5) * ROW;
        let gap = |i: usize| i as f32 * ROW;
        if layer {
            let l = match self.rows[i] {
                Row::Layer(l) | Row::Item(l, _) => l,
            };
            let head = self.rows.iter().position(|r| *r == Row::Layer(l));
            let head = head.unwrap_or(0);
            if i == head && upper {
                return (Spot::Layer(l + 1), gap(head));
            }
            let below = self.rows[head + 1..]
                .iter()
                .position(|r| matches!(r, Row::Layer(_)));
            return (Spot::Layer(l), gap(below.map_or(n, |b| head + 1 + b)));
        }
        match self.rows[i] {
            // Above a layer's head is the bottom of the layer over it.
            Row::Layer(l) if upper && i > 0 => (Spot::Item(l + 1, 0), gap(i)),
            Row::Layer(l) => (Spot::Item(l, usize::MAX), gap(i + 1)),
            Row::Item(l, k) if upper => (Spot::Item(l, k + 1), gap(i)),
            Row::Item(l, k) => (Spot::Item(l, k), gap(i + 1)),
        }
    }
}

impl Widget for LayerList {
    fn measure(&self, known: Size<Option<f32>>, _: Size<AvailableSpace>, _: &Text) -> Size<f32> {
        Size {
            width: known.width.unwrap_or(200.0),
            height: known.height.unwrap_or(self.rows.len() as f32 * ROW),
        }
    }
    fn measure_key(&self) -> u64 {
        self.rows.len() as u64
    }
    fn paint(&self, cx: &mut PaintCx) {
        let spot = cx.state.get::<ListState>().spot;
        let e = self.store.lock();
        for (n, row) in self.rows.iter().enumerate() {
            let r = Rect::new(cx.rect.x, cx.rect.y + n as f32 * ROW, cx.rect.w, ROW);
            let line = |cx: &mut PaintCx, s: &str, x: f32, w: f32, bold: bool, dim: bool| {
                let font = if bold { Font::BOLD } else { Font::DEFAULT };
                let s = cx.truncate(s, font, 13.0, w, 1);
                let c = if dim { cx.theme.muted } else { cx.theme.ink };
                cx.text(&s, font, 13.0, c, None, (r.x + x, r.y + 4.0));
            };
            match *row {
                // The list is rebuilt with the document, but not before this.
                Row::Layer(l) => {
                    let Some(layer) = e.doc.layers.get(l) else {
                        continue;
                    };
                    if layer.id == e.layer {
                        cx.fill(r, Rounding::Small, cx.theme.track.alpha(0.5));
                    }
                    line(
                        cx,
                        &layer.name,
                        8.0,
                        r.w - 2.0 * CELL - 12.0,
                        true,
                        layer.hidden,
                    );
                    let cell = |i: f32| {
                        let x = r.x + r.w - i * CELL;
                        [x + CELL / 2.0, r.y + ROW / 2.0]
                    };
                    lock(cx, cell(2.0), layer.locked);
                    eye(cx, cell(1.0), !layer.hidden);
                }
                Row::Item(l, i) => {
                    let Some(layer) = e.doc.layers.get(l) else {
                        continue;
                    };
                    let Some(item) = layer.items.get(i) else {
                        continue;
                    };
                    if e.selected == Some(item.id) {
                        cx.fill(r, Rounding::Small, cx.theme.selected);
                    }
                    let dim = layer.hidden || layer.locked;
                    line(cx, &item.name, 24.0, r.w - 32.0, false, dim);
                }
            }
        }
        if let Some((_, y)) = spot {
            let r = Rect::new(cx.rect.x, cx.rect.y + y - 1.0, cx.rect.w, 2.0);
            cx.fill(r, 1.0, cx.theme.accent);
        }
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let (top, right) = (cx.rect.y, cx.rect.x + cx.rect.w);
        match *ev {
            Event::PointerDown { x, y } if cx.hit(x, y) => {
                let Some(&row) = self.rows.get(((y - top) / ROW) as usize) else {
                    return;
                };
                cx.capture();
                let (id, layer) = match row {
                    Row::Layer(l) => {
                        let cell = ((right - x) / CELL) as usize;
                        if cell < 2 {
                            self.store.update(|e| {
                                e.seal();
                                e.edit("layer", |d| match (cell, &mut d.layers[l]) {
                                    (0, l) => l.hidden = !l.hidden,
                                    (_, l) => l.locked = !l.locked,
                                });
                                e.seal();
                            });
                            return;
                        }
                        (self.store.lock().doc.layers[l].id, true)
                    }
                    Row::Item(l, i) => (self.store.lock().doc.layers[l].items[i].id, false),
                };
                cx.state.get::<ListState>().pressed = Some((id, layer, [x, y]));
                self.store.update(|e| match layer {
                    true => {
                        e.select(None);
                        e.layer = id;
                    }
                    false => e.select(Some(id)),
                });
            }
            Event::PointerMove { x, y } => cx.with_state(|s: &mut ListState, cx| {
                let Some((_, layer, down)) = s.pressed else {
                    return;
                };
                if s.spot.is_some() || crate::doc::distance(down, [x, y]) > 6.0 {
                    s.spot = Some(self.spot(y - top, layer));
                    cx.request_redraw();
                }
            }),
            Event::PointerUp { .. } | Event::Cancel => {
                let s = std::mem::take(cx.state.get::<ListState>());
                if let (Some((id, ..)), Some((spot, _)), Event::PointerUp { .. }) =
                    (s.pressed, s.spot, ev)
                {
                    self.store.update(|e| e.put(id, spot));
                }
                cx.request_redraw();
            }
            _ => {}
        }
    }
}

fn eye(cx: &mut PaintCx, [x, y]: Point, open: bool) {
    let c = if open { cx.theme.ink } else { cx.theme.outline };
    let lids = [
        [[x - 8.0, y], [x, y - 9.0], [x + 8.0, y]],
        [[x + 8.0, y], [x, y + 9.0], [x - 8.0, y]],
    ];
    cx.path(&Path::outline(&lids, Stroke::new(1.5), &[]), c);
    if open {
        cx.fill(Rect::new(x - 2.5, y - 2.5, 5.0, 5.0), 2.5, c);
    } else {
        let slash = [[x - 6.0, y + 6.0], [x + 6.0, y - 6.0]];
        cx.path(&Path::stroke(&slash, Stroke::round(1.5)), c);
    }
}

fn lock(cx: &mut PaintCx, [x, y]: Point, on: bool) {
    let c = if on {
        cx.theme.ink
    } else {
        cx.theme.outline.alpha(0.6)
    };
    cx.fill(Rect::new(x - 5.0, y - 1.0, 10.0, 8.0), 1.5, c);
    // Open, the shackle stands up on one side.
    let foot = if on { y - 1.0 } else { y - 4.0 };
    let shackle = flatten(&[
        [[x - 3.0, y - 1.0], [x - 3.0, y - 3.0], [x - 3.0, y - 4.0]],
        [[x - 3.0, y - 4.0], [x - 3.0, y - 7.5], [x, y - 7.5]],
        [[x, y - 7.5], [x + 3.0, y - 7.5], [x + 3.0, y - 4.0]],
        [[x + 3.0, y - 4.0], [x + 3.0, y - 4.0], [x + 3.0, foot]],
    ]);
    cx.path(&Path::stroke(&shackle, Stroke::new(1.5)), c);
}

fn field(label: &str, e: impl Into<Element>) -> Element {
    row([
        small(label)
            .color(Role::Muted)
            .width(64.0)
            .shrink(0.0)
            .into(),
        container(e).fill().into(),
    ])
    .gap(8.0)
    .align(AlignItems::CENTER)
    .into()
}

fn number(
    v: f32,
    range: std::ops::RangeInclusive<f64>,
    f: impl Fn(&mut EventCx, f32) + 'static,
) -> Element {
    // Fractions the pointer leaves are too long for the field.
    number_input((f64::from(v) * 10.0).round() / 10.0)
        .range(range)
        .decimals(if v.fract().abs() < 0.05 { 0 } else { 1 })
        .step(1.0)
        .padding_xy(8.0, 4.0)
        .min_height(CONTROL)
        .on_change(move |cx, v| f(cx, v as f32))
        .into()
}

fn pair(label: &str, a: Element, b: Element) -> Element {
    field(
        label,
        row([a, b].map(|e| container(e).fill().into())).gap(6.0),
    )
}

/// Swatches of the theme, a field for any color, and its opacity.
fn paint(s: &Ed, p: Paint, set: impl Fn(&mut Editor, Paint) + Clone + 'static) -> Element {
    let swatches = ROLES.map(|(_, _, role)| {
        let on = p.ink == Ink::Role(role);
        let set = set.clone();
        let edge = if on { Role::Accent } else { Role::Outline };
        let pick = s.with(move |e| {
            let ink = Ink::Role(role);
            set(e, Paint { ink, ..p })
        });
        button(spacer().width(16.0).height(16.0).bg(role).radius(8.0))
            .flat()
            .color(edge)
            .radius(dfui::tokens::radius::PILL)
            .min_height(0.0)
            .padding(if on { 3.0 } else { 1.0 })
            .on_click(pick)
            .into()
    });
    let (store, typed) = (s.clone(), set.clone());
    let color = stateful(move |draft: &Option<(Paint, String)>, h| {
        let own = draft.as_ref().filter(|d| d.0 == p).map(|d| d.1.clone());
        let shown = own.unwrap_or_else(|| p.into());
        let valid = Paint::try_from(shown.clone()).is_ok();
        let (store, set) = (store.clone(), typed.clone());
        input(shown)
            .size(TextSize::Label)
            .color(if valid { Role::Ink } else { Role::Danger })
            .on_change(move |cx, t: String| {
                let new = Paint::try_from(t.clone()).unwrap_or(p);
                cx.update(h, move |d| *d = Some((new, t)));
                store.update(|e| set(e, new));
            })
    });
    let fade = slider(p.opacity(), 0.0..=1.0)
        .height(CONTROL)
        .on_change(s.set(move |e, v: f32| {
            let percent = (v * 100.0).round() as u8;
            set(e, Paint { percent, ..p });
        }));
    column([
        row(swatches)
            .wrap()
            .gap(5.0)
            .align(AlignItems::CENTER)
            .into(),
        field("Color", color),
        field("Opacity", fade),
    ])
    .gap(8.0)
    .into()
}

fn check(
    on: bool,
    label: impl Into<Element>,
    f: impl Fn(&mut EventCx, bool) + 'static,
) -> Container {
    row([
        checkbox(on).width(18.0).height(18.0).on_change(f).into(),
        label.into(),
    ])
    .gap(8.0)
    .align(AlignItems::CENTER)
}

fn section(children: impl IntoIterator<Item = Element>) -> Container {
    column(children).gap(6.0)
}

pub fn right(s: &Ed, files: &Files, e: &Editor) -> Element {
    // Each selection has fields, with their drafts and carets, of its own.
    let (body, key) = match e.item() {
        Some(i) => (item(s, e, i), i.id),
        None => (page(s, files, e), 0),
    };
    let body = Element::from(body.padding(12.0)).key(key);
    container(scroll(container(body)).fill())
        .width(244.0)
        .shrink(0.0)
        .bg(Role::Surface)
        .into()
}

fn page(s: &Ed, files: &Files, e: &Editor) -> Container {
    let d = &e.doc;
    let layer = d.layers.iter().find(|l| l.id == e.layer);
    let size = 1.0..=10_000.0;
    let back = d.background;
    section([
        title("Page"),
        field(
            "Name",
            input(d.name.clone()).on_change(s.set(|e, v| e.edit("page name", |d| d.name = v))),
        ),
        field(
            "Exports",
            small(export::type_name(&d.name)).color(Role::Muted),
        ),
        pair(
            "Size",
            number(
                d.width,
                size.clone(),
                s.set(|e, v| e.edit("page w", |d| d.width = v)),
            ),
            number(
                d.height,
                size,
                s.set(|e, v| e.edit("page h", |d| d.height = v)),
            ),
        ),
        check(
            back.is_some(),
            small("Background"),
            s.set(|e, on: bool| {
                e.edit("page back", |d| {
                    d.background = on.then_some(Paint::role(Role::Surface));
                });
            }),
        )
        .into(),
        back.map(|p| {
            paint(s, p, |e, p| {
                e.edit("page color", |d| d.background = Some(p))
            })
        })
        .into(),
        layer
            .map(|l| {
                let id = l.id;
                let rename = s.set(move |e: &mut Editor, v: String| {
                    e.edit("layer name", |d| {
                        d.layers
                            .iter_mut()
                            .filter(|l| l.id == id)
                            .for_each(|l| l.name = v.clone());
                    });
                });
                section([
                    title("Layer"),
                    field("Name", input(l.name.clone()).on_change(rename)),
                ])
                .padding_top(12.0)
            })
            .into(),
        reference(s, files, e).padding_top(12.0).into(),
    ])
}

fn reference(s: &Ed, files: &Files, e: &Editor) -> Container {
    let files = files.clone();
    let choose = |label| action(label, !e.picking, move |_| files.refer());
    let Some(r) = &e.doc.reference else {
        return section([title("Reference image"), row([choose("Choose…")]).into()]);
    };
    let name = r.path.file_name().unwrap_or_default().to_string_lossy();
    let name = match e.picture() {
        Some(_) => small(name).color(Role::Muted),
        None => small(format!("{name} can't be read")).color(Role::Danger),
    };
    let f = r.frame;
    let far = -10_000.0..=10_000.0;
    let set = |tag: &'static str, f: fn(&mut Frame, f32)| {
        s.set(move |e: &mut Editor, v: f32| e.edit_reference(tag, |r| f(&mut r.frame, v)))
    };
    let fade = slider(f32::from(r.percent) / 100.0, 0.0..=1.0)
        .height(CONTROL)
        .on_change(s.set(|e, v: f32| {
            e.edit_reference("ref opacity", |r| r.percent = (v * 100.0).round() as u8);
        }));
    section([
        title("Reference image"),
        name.max_lines(1).into(),
        field("Opacity", fade),
        pair(
            "Position",
            number(f.x, far.clone(), set("ref x", |f, v| f.x = v)),
            number(f.y, far, set("ref y", |f, v| f.y = v)),
        ),
        field(
            "Width",
            number(
                f.w,
                1.0..=10_000.0,
                set("ref w", |f, v| (f.w, f.h) = (v, f.h * v / f.w)),
            ),
        ),
        check(
            e.faded,
            small("See-through components"),
            s.set(|e, on| e.faded = on),
        )
        .into(),
        row([
            choose("Change…"),
            action("Fit page", true, s.with(Editor::match_page)),
            action(
                "Remove",
                true,
                s.with(|e| {
                    e.seal();
                    e.edit("reference", |d| d.reference = None);
                    e.seal();
                }),
            ),
        ])
        .gap(6.0)
        .into(),
    ])
}

fn item(s: &Ed, e: &Editor, i: &Item) -> Container {
    let r = i.bounds();
    let far = -10_000.0..=10_000.0;
    let set = |f: fn(&mut Rect, f32)| {
        s.set(move |e: &mut Editor, v: f32| {
            e.edit_item("frame", |i| {
                let mut r = i.bounds();
                f(&mut r, v);
                i.set_bounds(r);
            });
        })
    };
    let size = 0.0..=10_000.0;
    let rename = s.set(|e: &mut Editor, v: String| e.edit_item("name", |i| i.name = v));
    let own = match &i.kind {
        Kind::Shape(o) => shape(s, e, o),
        Kind::Text(t) => section([
            field(
                "Text",
                input(t.text.clone())
                    .lines(1..=4)
                    .on_change(s.set(|e, v: String| {
                        e.edit_item("text", |i| {
                            if let Kind::Text(t) = &mut i.kind {
                                t.text = v;
                            }
                        });
                    })),
            ),
            field(
                "Size",
                number(
                    t.size,
                    4.0..=400.0,
                    s.set(|e, v| edit_text(e, "size", |t| t.size = v)),
                ),
            ),
            choice(["Start", "Center", "End"], t.align as usize)
                .on_change(s.set(|e, i: usize| {
                    let align = [Align::Start, Align::Center, Align::End][i];
                    edit_text(e, "align", |t| t.align = align);
                }))
                .into(),
            check(
                t.bold,
                small("Bold"),
                s.set(|e, on| edit_text(e, "bold", |t| t.bold = on)),
            )
            .into(),
            check(
                t.bound,
                small("The app sets this text"),
                s.set(|e, on| edit_text(e, "bound", |t| t.bound = on)),
            )
            .into(),
            paint(s, t.color, |e, p| edit_text(e, "color", |t| t.color = p)),
        ]),
        Kind::Image(p) => section([field(
            "Radius",
            number(p.radius, 0.0..=999.0, s.set(radius)),
        )]),
        Kind::Button(b) => section([
            field(
                "Label",
                input(b.text.clone()).on_change(s.set(|e, v: String| {
                    e.edit_item("label", |i| {
                        if let Kind::Button(b) = &mut i.kind {
                            b.text = v;
                        }
                    });
                })),
            ),
            field("Radius", number(b.radius, 0.0..=999.0, s.set(radius))),
            paint(s, b.color, |e, p| {
                e.edit_item("color", |i| {
                    if let Kind::Button(b) = &mut i.kind {
                        b.color = p;
                    }
                });
            }),
        ]),
        Kind::Slot(_) => section([small("The app puts an element of its own here.")
            .color(Role::Muted)
            .into()]),
    };
    section([
        title(match &i.kind {
            Kind::Shape(_) => "Shape",
            Kind::Text(_) => "Text",
            Kind::Image(_) => "Image",
            Kind::Button(_) => "Button",
            Kind::Slot(_) => "Slot",
        }),
        field("Name", input(i.name.clone()).on_change(rename)),
        pair(
            "Position",
            number(r.x, far.clone(), set(|r, v| r.x = v)),
            number(r.y, far, set(|r, v| r.y = v)),
        ),
        pair(
            "Size",
            number(r.w, size.clone(), set(|r, v| r.w = v.max(1.0))),
            number(r.h, size, set(|r, v| r.h = v.max(1.0))),
        ),
        own.into(),
        row([
            action("Duplicate", true, s.with(Editor::duplicate)),
            action(
                "Delete",
                true,
                s.with(|e| {
                    e.pick_node(None);
                    e.delete();
                }),
            ),
        ])
        .gap(6.0)
        .padding_top(8.0)
        .into(),
    ])
}

fn edit_text(e: &mut Editor, tag: &str, f: impl FnOnce(&mut crate::doc::Label)) {
    e.edit_item(tag, |i| {
        if let Kind::Text(t) = &mut i.kind {
            f(t);
        }
    });
}

fn radius(e: &mut Editor, v: f32) {
    e.edit_item("radius", |i| match &mut i.kind {
        Kind::Image(p) => p.radius = v,
        Kind::Button(b) => b.radius = v,
        _ => {}
    });
}

fn edit_line(e: &mut Editor, tag: &str, f: impl FnOnce(&mut Line)) {
    e.edit_shape(tag, |s| {
        if let Some(l) = &mut s.line {
            f(l);
        }
    });
}

fn shape(s: &Ed, e: &Editor, o: &Outline) -> Container {
    // The segment leaving the selected node, which an open line's end lacks.
    let segment = e.node.filter(|n| *n < o.segments());
    let bent = segment.is_some_and(|n| o.nodes[n].bend.is_some());
    let spare = o.nodes.len() > if o.closed { 3 } else { 2 };
    let picked = e.nodes();
    let points = match e.node {
        Some(_) if picked.len() > 1 => format!("{} of {} points", picked.len(), o.nodes.len()),
        Some(n) => format!("Point {} of {}", n + 1, o.nodes.len()),
        None => format!("{} points", o.nodes.len()),
    };
    let node = e.node.and_then(|n| Some((n, o.nodes.get(n)?.at)));
    // Of corners that differ, the largest shows; typing makes them alike.
    let largest = |of: &mut dyn Iterator<Item = usize>| {
        let radii = of.filter_map(|i| o.nodes.get(i)).map(|n| n.round);
        radii.fold(0.0, f32::max)
    };
    let corners = picked.iter().any(|i| o.is_corner(*i));
    let place = node.map(|(n, at)| {
        let to = |k: usize| {
            s.set(move |e: &mut Editor, v: f32| {
                e.edit_shape("point", |s| {
                    if let Some(node) = s.nodes.get_mut(n) {
                        node.at[k] = v;
                    }
                });
            })
        };
        let far = -10_000.0..=10_000.0;
        pair(
            "Point",
            number(at[0], far.clone(), to(0)),
            number(at[1], far, to(1)),
        )
    });
    let line = o.line.as_ref().map(|l| {
        let dashes = l.style == Dash::Dashed;
        let gap = number(
            l.off,
            0.5..=999.0,
            s.set(|e, v| edit_line(e, "gap", |l| l.off = v)),
        );
        section([
            field(
                "Width",
                number(
                    l.width,
                    0.0..=200.0,
                    s.set(|e, v| edit_line(e, "width", |l| l.width = v)),
                ),
            ),
            choice(["Solid", "Dashed", "Dotted"], l.style as usize)
                .on_change(s.set(|e, i: usize| {
                    let style = [Dash::Solid, Dash::Dashed, Dash::Dotted][i];
                    edit_line(e, "dash", |l| l.style = style);
                }))
                .into(),
            match l.style {
                Dash::Solid => None::<Container>.into(),
                Dash::Dotted => field("Spacing", gap),
                Dash::Dashed => pair(
                    "Dash, gap",
                    number(
                        l.on,
                        0.5..=999.0,
                        s.set(|e, v| edit_line(e, "dash on", |l| l.on = v)),
                    ),
                    gap,
                ),
            },
            (dashes || l.style == Dash::Solid && !o.closed)
                .then(|| {
                    check(
                        l.round,
                        small("Round ends"),
                        s.set(|e, on| edit_line(e, "round", |l| l.round = on)),
                    )
                })
                .into(),
            paint(s, l.color, |e, p| {
                edit_line(e, "line color", |l| l.color = p)
            }),
        ])
    });
    section([
        small(points).color(Role::Muted).into(),
        place.into(),
        field(
            "Round all",
            number(
                largest(&mut (0..o.nodes.len())),
                0.0..=999.0,
                s.set(|e, v| e.round(true, v)),
            ),
        ),
        corners
            .then(|| {
                let set = s.set(|e: &mut Editor, v| e.round(false, v));
                let now = largest(&mut picked.iter().copied());
                field("Round selected", number(now, 0.0..=999.0, set))
            })
            .into(),
        row([
            action(
                "Add",
                segment.is_some(),
                s.with(|e| {
                    let Some(n) = e.node else { return };
                    e.seal();
                    e.edit_shape("split", |s| {
                        s.split(n, 0.5);
                    });
                    e.seal();
                    e.pick_node(Some(n + 1));
                }),
            ),
            action("Remove", node.is_some() && spare, s.with(Editor::delete)),
            action(
                "Straighten",
                bent,
                s.with(|e| {
                    if let Some(n) = e.node {
                        e.seal();
                        e.edit_shape("straighten", |s| s.nodes[n].bend = None);
                        e.seal();
                    }
                }),
            ),
        ])
        .gap(6.0)
        .justify(JustifyContent::START)
        .into(),
        check(
            o.closed,
            small("Closed"),
            s.set(|e, on| {
                e.edit_shape("closed", |s| {
                    // Three nodes make an area, and an open line's last one
                    // has no segment to bend.
                    s.closed = on && s.nodes.len() > 2;
                    if !s.closed
                        && let Some(n) = s.nodes.last_mut()
                    {
                        n.bend = None;
                    }
                });
            }),
        )
        .into(),
        check(
            o.fill.is_some(),
            title("Fill"),
            s.set(|e, on: bool| {
                e.edit_shape("fill", |s| {
                    s.fill = on.then_some(Paint::role(Role::Selected));
                });
            }),
        )
        .into(),
        o.fill
            .map(|p| {
                paint(s, p, |e, p| {
                    e.edit_shape("fill color", |s| s.fill = Some(p))
                })
            })
            .into(),
        check(
            o.line.is_some(),
            title("Line"),
            s.set(|e, on: bool| {
                e.edit_shape("line", |s| {
                    s.line = on.then(|| Line::new(Paint::role(Role::Accent), 2.0));
                });
            }),
        )
        .into(),
        line.into(),
        check(
            o.text.is_some(),
            title("Text along it"),
            s.set(|e, on: bool| {
                e.edit_shape("caption", |s| {
                    s.text = on.then(|| Caption::new(Paint::role(Role::Ink)));
                });
            }),
        )
        .into(),
        o.text.as_ref().map(|t| caption(s, t)).into(),
    ])
}

fn edit_caption(e: &mut Editor, tag: &str, f: impl FnOnce(&mut Caption)) {
    e.edit_shape(tag, |s| {
        if let Some(t) = &mut s.text {
            f(t);
        }
    });
}

fn caption(s: &Ed, t: &Caption) -> Container {
    let far = -10_000.0..=10_000.0;
    section([
        field(
            "Text",
            input(t.text.clone())
                .on_change(s.set(|e, v: String| edit_caption(e, "caption text", |t| t.text = v))),
        ),
        field(
            "Size",
            number(
                t.size,
                4.0..=400.0,
                s.set(|e, v| edit_caption(e, "caption size", |t| t.size = v)),
            ),
        ),
        choice(["Start", "Center", "End"], t.align as usize)
            .on_change(s.set(|e, i: usize| {
                let align = [Align::Start, Align::Center, Align::End][i];
                edit_caption(e, "caption align", |t| t.align = align);
            }))
            .into(),
        pair(
            "Shift, lift",
            number(
                t.shift,
                far.clone(),
                s.set(|e, v| edit_caption(e, "caption shift", |t| t.shift = v)),
            ),
            number(
                t.lift,
                far,
                s.set(|e, v| edit_caption(e, "caption lift", |t| t.lift = v)),
            ),
        ),
        check(
            t.flip,
            small("Other way around"),
            s.set(|e, on| edit_caption(e, "caption flip", |t| t.flip = on)),
        )
        .into(),
        check(
            t.bold,
            small("Bold"),
            s.set(|e, on| edit_caption(e, "caption bold", |t| t.bold = on)),
        )
        .into(),
        check(
            t.bound,
            small("The app sets this text"),
            s.set(|e, on| edit_caption(e, "caption bound", |t| t.bound = on)),
        )
        .into(),
        paint(s, t.color, |e, p| {
            edit_caption(e, "caption color", |t| t.color = p)
        }),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_between_rows_names_the_layer_it_shows_in() {
        let mut e = Editor::new(Document::new(), None);
        e.add(Part::Text, None);
        e.add(Part::Text, None);
        e.layer = 1;
        e.add(Part::Star, None);
        let list = LayerList {
            rows: rows(&e.doc),
            store: Store::new(Editor::default()),
        };
        // Content, two texts, Decoration, a star.
        let drop = |row: f32, layer| list.spot(row * ROW, layer).0;
        assert_eq!(drop(0.9, false), Spot::Item(1, usize::MAX));
        assert_eq!(drop(1.1, false), Spot::Item(1, 2));
        assert_eq!(drop(2.9, false), Spot::Item(1, 0));
        assert_eq!(drop(3.1, false), Spot::Item(1, 0));
        assert_eq!(drop(3.9, false), Spot::Item(0, usize::MAX));
        assert_eq!(drop(9.0, false), Spot::Item(0, 0));
        assert_eq!(drop(0.1, true), Spot::Layer(2));
        assert_eq!(drop(4.9, true), Spot::Layer(0));
    }
}
