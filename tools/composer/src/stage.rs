//! The artboard: paints the document as the exported code will, over the
//! reference image, with handles for the selected item on top.

use dfui::path::{Point, Stroke, dash, flatten, length};
use dfui::taffy::Style;
use dfui::tokens::gesture::DOUBLE_TAP;
use dfui::widgets::Store;
use dfui::{
    Color, Element, Elevation, Event, EventCx, Font, Instant, PaintCx, Path, Rect, Role, Shape,
    Widget,
};

use crate::doc::{Align, Caption, Item, Kind, Label, Outline, Push, at, distance, lerp};
use crate::editor::{Editor, Tool, View};

/// Handles and guides, unlike any theme color.
pub const MARK: Color = Color::hex(0xd6246e);
/// How near a handle or line a press counts, screen px.
const REACH: f32 = 9.0;
/// A press that moves less is a click, screen px.
const SLOP: f32 = 3.0;
/// The resize frame of a shape keeps this far from its nodes, screen px.
const OUTSET: f32 = 18.0;
/// Segments shorter than this on screen have no bend handle.
const ROOM: f32 = 30.0;

/// Handles and guides over [`page`] and [`items`], and all input.
pub struct Stage(pub Store<Editor>);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Drag {
    #[default]
    None,
    Pan,
    /// Where in the item it was taken, from its top left, document px.
    Move(Point),
    /// Which sides follow the pointer, -1 to 1 on each axis, and the box
    /// it started from.
    Size([i8; 2], Rect),
    Node(usize),
    Bend(usize),
}

#[derive(Default)]
struct State {
    drag: Drag,
    down: Point,
    last: Point,
    moved: bool,
    click: Option<(Instant, Point)>,
    hover: Option<Point>,
}

/// The page with its reference image, below the components.
pub fn page(cx: &mut PaintCx, e: &mut Editor) {
    // Painted before the rest, which places itself by it.
    e.stage = cx.rect;
    cx.fill(cx.rect, 0.0, cx.theme.track);
    let v = e.view();
    let r = v.rect(Rect::new(0.0, 0.0, e.doc.width, e.doc.height));
    cx.with_clip(cx.rect, |cx| {
        cx.shadow(r, 0.0, Elevation::Low);
        cx.fill(r, 0.0, cx.theme.background);
        if let Some(b) = e.doc.background {
            cx.fill(r, 0.0, b.color(cx.theme));
        }
        let reference = e.doc.reference.as_ref().filter(|_| !e.unreferenced);
        if let (Some(i), Some(bitmap)) = (reference, e.picture()) {
            let tint = Color::WHITE.alpha(f32::from(i.percent) / 100.0);
            let at = v.rect(i.frame.rect());
            cx.with_clip(r, |cx| cx.image(at, bitmap, 0.0, tint));
        }
    });
}

/// The components on their layers.
pub fn items(cx: &mut PaintCx, e: &Editor) {
    let v = e.view();
    let page = Rect::new(0.0, 0.0, e.doc.width, e.doc.height);
    cx.with_clip(cx.rect, |cx| {
        cx.with_clip(v.rect(page), |cx| {
            let shown = e.doc.layers.iter().filter(|l| !l.hidden);
            for item in shown.flat_map(|l| &l.items) {
                draw(cx, item, v, page);
            }
        });
    });
}

impl From<Stage> for Element {
    fn from(s: Stage) -> Element {
        Element::new(s)
    }
}

/// The selected item's frame on screen.
fn frame(item: &Item, v: View) -> Rect {
    let r = v.rect(item.bounds());
    match item.shape() {
        Some(_) => Rect::new(
            r.x - OUTSET,
            r.y - OUTSET,
            r.w + 2.0 * OUTSET,
            r.h + 2.0 * OUTSET,
        ),
        None => r,
    }
}

/// The resize handles on `r` and the sides each moves.
fn sizers(r: Rect) -> impl Iterator<Item = ([i8; 2], Point)> {
    let sides = [-1i8, 0, 1];
    let all = sides.into_iter().flat_map(move |x| sides.map(|y| [x, y]));
    all.filter(|s| *s != [0, 0]).map(move |s| {
        let on = |from: f32, len: f32, k: i8| from + len * (f32::from(k) + 1.0) / 2.0;
        (s, [on(r.x, r.w, s[0]), on(r.y, r.h, s[1])])
    })
}

/// The bend handles of `s` that have room, on screen.
fn benders(s: &Outline, v: View) -> impl Iterator<Item = (usize, Point)> {
    (0..s.segments()).filter_map(move |i| {
        let q = s.segment(i);
        let long = distance(q[0], q[1]) + distance(q[1], q[2]);
        (long * v.zoom >= ROOM).then(|| (i, v.to_screen(at(q, 0.5))))
    })
}

/// What a press at `p` on screen takes hold of.
fn handle(e: &Editor, p: Point) -> Option<Drag> {
    let item = e.item().filter(|_| e.editable())?;
    let v = e.view();
    let near = |q: Point| distance(p, q) <= REACH;
    if let Some(s) = item.shape() {
        let nodes = s.nodes.iter().map(|n| v.to_screen(n.at));
        // The nearest, as nodes may lie closer together than the reach.
        let node = nodes
            .enumerate()
            .filter(|(_, q)| near(*q))
            .min_by(|a, b| distance(p, a.1).total_cmp(&distance(p, b.1)));
        if let Some((i, _)) = node {
            return Some(Drag::Node(i));
        }
        if let Some((i, _)) = benders(s, v).find(|(_, q)| near(*q)) {
            return Some(Drag::Bend(i));
        }
    }
    sizers(frame(item, v))
        .find(|(_, q)| near(*q))
        .map(|(side, _)| Drag::Size(side, item.bounds()))
}

/// `r` with the given sides moved to `p`, at least a pixel large; `square`
/// keeps its proportions.
fn resized(r: Rect, side: [i8; 2], p: Point, square: bool) -> Rect {
    let axis = |at: f32, len: f32, k: i8, p: f32| match k {
        -1 => {
            let to = p.min(at + len - 1.0);
            (to, at + len - to)
        }
        1 => (at, (p - at).max(1.0)),
        _ => (at, len),
    };
    let (x, mut w) = axis(r.x, r.w, side[0], p[0]);
    let (y, mut h) = axis(r.y, r.h, side[1], p[1]);
    if square && side[0] != 0 && side[1] != 0 && r.w > 0.0 && r.h > 0.0 {
        let k = (w / r.w).max(h / r.h);
        (w, h) = (r.w * k, r.h * k);
    }
    // The side opposite the handle stays where it was.
    let x = if side[0] < 0 { r.x + r.w - w } else { x };
    let y = if side[1] < 0 { r.y + r.h - h } else { y };
    Rect::new(x, y, w, h)
}

impl Stage {
    fn press(&self, s: &mut State, p: Point, now: Instant, shift: bool) {
        let again = s.click.take().is_some_and(|(t, q)| {
            now.saturating_duration_since(t) <= DOUBLE_TAP && distance(p, q) <= REACH
        });
        s.click = (!again).then_some((now, p));
        (s.down, s.last, s.moved) = (p, p, false);
        self.0.update(|e| {
            let v = e.view();
            let at = v.to_doc(p);
            e.seal();
            if e.tool == Tool::Pen {
                s.click = None;
                let to = e.align_node(usize::MAX, at);
                e.guides = (None, None);
                // The first node is where it is, on the grid or not.
                let closes = e.shape().and_then(|s| s.nodes.first()).map(|n| n.at);
                let to = closes
                    .filter(|f| distance(v.to_screen(*f), p) <= REACH)
                    .unwrap_or(to);
                s.drag = e.pen(to, REACH / v.zoom).map_or(Drag::None, Drag::Node);
                return;
            }
            let held = handle(e, p);
            if again && !shift && self.double(e, held, at) {
                s.drag = Drag::None;
                return;
            }
            if let Some(d) = held {
                s.drag = d;
                match d {
                    Drag::Node(i) if shift => {
                        e.toggle_node(i);
                        s.drag = Drag::None;
                    }
                    // One of several takes the others along.
                    Drag::Node(i) => e.lead_node(i),
                    Drag::Bend(i) => e.pick_node(Some(i)),
                    _ => {}
                }
                return;
            }
            let id = e.pick(at, REACH / 2.0 / v.zoom);
            e.select(id);
            e.pick_node(None);
            s.drag = match e.item() {
                Some(i) => {
                    let r = i.bounds();
                    Drag::Move([at[0] - r.x, at[1] - r.y])
                }
                None => Drag::Pan,
            };
        });
    }

    /// Adds or removes a node where a double click at `at` asks for it.
    fn double(&self, e: &mut Editor, held: Option<Drag>, at: Point) -> bool {
        let reach = REACH / e.zoom();
        let near = e.shape().and_then(|s| s.nearest(at));
        let (i, t) = match (held, near) {
            (Some(Drag::Node(i)), _) => {
                e.pick_node(Some(i));
                e.delete();
                return true;
            }
            (Some(Drag::Bend(i)), _) => (i, 0.5),
            (_, Some((i, t, d))) if d <= reach && e.editable() => (i, t),
            _ => return false,
        };
        let mut node = i;
        e.edit_shape("split", |s| node = s.split(i, t));
        e.seal();
        e.pick_node(Some(node));
        true
    }

    fn drag(&self, s: &mut State, p: Point, shift: bool) {
        let step = [p[0] - s.last[0], p[1] - s.last[1]];
        s.last = p;
        self.0.update(|e| {
            let v = e.view();
            let q = v.to_doc(p);
            match s.drag {
                Drag::None => {}
                Drag::Pan => e.pan(step[0], step[1]),
                Drag::Move(grab) => {
                    let Some(r) = e.item().filter(|_| e.editable()).map(Item::bounds) else {
                        return;
                    };
                    let mut to = Rect::new(q[0] - grab[0], q[1] - grab[1], r.w, r.h);
                    if shift {
                        // Straight along whichever axis it went further.
                        let from = v.to_doc(s.down);
                        match (q[0] - from[0]).abs() > (q[1] - from[1]).abs() {
                            true => to.y = from[1] - grab[1],
                            false => to.x = from[0] - grab[0],
                        }
                    }
                    let id = e.selected.unwrap_or_default();
                    let to = e.align(id, to);
                    e.edit_item("move", |i| i.set_bounds(to));
                }
                Drag::Size(side, r) => {
                    // The frame of a shape is off its box by `OUTSET`.
                    let off = match e.shape() {
                        Some(_) => OUTSET / v.zoom,
                        None => 0.0,
                    };
                    let to = [0, 1].map(|k| e.to_grid(q[k] - off * f32::from(side[k])));
                    e.edit_item("resize", |i| i.set_bounds(resized(r, side, to, shift)));
                }
                Drag::Node(n) => {
                    let to = e.align_node(n, q);
                    let from = e.shape().and_then(|s| s.nodes.get(n)).map(|n| n.at);
                    if let Some(from) = from {
                        e.move_nodes("move node", to[0] - from[0], to[1] - from[1]);
                    }
                }
                Drag::Bend(n) => {
                    let slack = 5.0 / v.zoom;
                    e.edit_shape("bend", |s| {
                        if n < s.segments() {
                            s.bend(n, q, slack);
                        }
                    });
                }
            }
        });
    }
}

impl Widget for Stage {
    fn style(&self) -> Style {
        Style {
            flex_grow: 1.0,
            ..Style::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        let hover = cx.state.get::<State>().hover;
        let e = &*self.0.lock();
        cx.with_clip(cx.rect, |cx| {
            let v = e.view();
            guides(cx, e, v);
            if let Some(item) = e.item() {
                handles(cx, e, item, v);
            }
            if let (Tool::Pen, Some(to)) = (e.tool, hover) {
                pen(cx, e, v, to);
            }
            let zoom = format!("{:.0}%", v.zoom * 100.0);
            let at = (cx.rect.x + 12.0, cx.rect.y + cx.rect.h - 26.0);
            cx.text(&zoom, Font::DEFAULT, 12.0, cx.theme.muted, None, at);
        });
    }

    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let (now, shift) = (cx.now, cx.shift);
        match *ev {
            Event::PointerDown { x, y } if cx.hit(x, y) => {
                cx.capture();
                cx.with_state(|s: &mut State, _| self.press(s, [x, y], now, shift));
            }
            Event::PointerMove { x, y } => cx.with_state(|s: &mut State, cx| {
                s.hover = Some([x, y]);
                s.moved |= distance(s.down, [x, y]) > SLOP;
                if s.drag != Drag::None && s.moved {
                    self.drag(s, [x, y], shift);
                } else if self.0.lock().tool == Tool::Pen {
                    cx.request_redraw();
                }
            }),
            Event::PointerUp { .. } | Event::Cancel => {
                let s = cx.state.get::<State>();
                let (was, moved) = (std::mem::take(&mut s.drag), s.moved);
                match was {
                    Drag::None => {}
                    // A click, not a drag, on one of several picks it alone.
                    Drag::Node(i) if !moved => self.0.update(|e| e.pick_node(Some(i))),
                    _ => self.0.update(Editor::seal),
                }
            }
            Event::Leave => {
                cx.state.get::<State>().hover = None;
                cx.request_redraw();
            }
            Event::Wheel { x, y, dx, dy } if cx.hit(x, y) => {
                self.0.update(|e| e.pan(dx, dy));
                cx.stop();
            }
            Event::Pinch { x, y, scale } if cx.hit(x, y) => {
                self.0.update(|e| e.zoom_by(scale, [x, y]));
                cx.stop();
            }
            _ => {}
        }
    }
}

/// Lines across the page where the dragged thing lines up.
fn guides(cx: &mut PaintCx, e: &Editor, v: View) {
    let r = cx.rect;
    if let Some(x) = e.guides.0 {
        let x = v.to_screen([x, 0.0])[0];
        cx.fill(Rect::new(x - 0.5, r.y, 1.0, r.h), 0.0, MARK.alpha(0.6));
    }
    if let Some(y) = e.guides.1 {
        let y = v.to_screen([0.0, y])[1];
        cx.fill(Rect::new(r.x, y - 0.5, r.w, 1.0), 0.0, MARK.alpha(0.6));
    }
}

fn dot(cx: &mut PaintCx, [x, y]: Point, size: f32, round: bool, fill: Color) {
    let r = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
    let radius = if round { size / 2.0 } else { 1.0 };
    cx.fill_bordered(r, radius, fill, 1.5, MARK);
}

/// A dashed frame, 1 px wide.
fn dashed(cx: &mut PaintCx, r: Rect, color: Color) {
    let (x, y) = (r.x + r.w, r.y + r.h);
    let ring = [[r.x, r.y], [x, r.y], [x, y], [r.x, y], [r.x, r.y]];
    let dashes = dash(&ring, &[4.0, 3.0]);
    let contours = dashes
        .iter()
        .flat_map(|d| Path::stroke(d, Stroke::new(1.0)).contours);
    let path = Path {
        contours: contours.collect(),
    };
    cx.path(&path, color);
}

fn handles(cx: &mut PaintCx, e: &Editor, item: &Item, v: View) {
    let r = frame(item, v);
    dashed(cx, r, MARK.alpha(0.7));
    if !e.editable() || e.tool == Tool::Pen && item.shape().is_none() {
        return;
    }
    let idle = Color::WHITE;
    if e.tool == Tool::Select {
        for (_, p) in sizers(r) {
            dot(cx, p, 7.0, false, idle);
        }
    }
    let Some(s) = item.shape() else { return };
    let line: Vec<Point> = dfui::path::flatten(&s.quads())
        .into_iter()
        .map(|p| v.to_screen(p))
        .collect();
    cx.path(&Path::stroke(&line, Stroke::new(1.0)), MARK.alpha(0.7));
    if e.tool == Tool::Select {
        for (_, p) in benders(s, v) {
            dot(cx, p, 8.0, true, idle);
        }
    }
    let picked = e.nodes();
    for (i, n) in s.nodes.iter().enumerate() {
        let on = picked.contains(&i);
        dot(
            cx,
            v.to_screen(n.at),
            10.0,
            false,
            if on { MARK } else { idle },
        );
    }
}

/// The line the pen would add.
fn pen(cx: &mut PaintCx, e: &Editor, v: View, to: Point) {
    let drawing = e.shape().filter(|s| e.node.is_some() && !s.closed);
    if let Some(last) = drawing.and_then(|s| s.nodes.last()) {
        let line = Path::stroke(&[v.to_screen(last.at), to], Stroke::new(1.0));
        cx.path(&line, MARK);
    }
    dot(cx, to, 6.0, true, Color::WHITE);
}

/// `item` as the exported code draws it, or for what the app fills in, a
/// stand-in. Outlines are cut at `page`, as in the exported canvas.
pub fn draw(cx: &mut PaintCx, item: &Item, v: View, page: Rect) {
    let r = v.rect(item.bounds());
    match &item.kind {
        Kind::Shape(s) => {
            if s.segments() == 0 {
                return;
            }
            let on = v.rect(page);
            if let Some(fill) = s.fill {
                cx.shape(&Shape::new(s.area(), page), on, fill.color(cx.theme));
            }
            if let Some(l) = s.line.as_ref().filter(|l| l.width > 0.0) {
                let path = Path::outline(&s.drawn(), l.stroke(), &l.pattern());
                cx.shape(&Shape::new(path, page), on, l.color.color(cx.theme));
            }
            if let Some(t) = &s.text {
                caption(cx, s, t, v);
            }
        }
        Kind::Text(t) => label(cx, t, r, v.zoom),
        Kind::Image(i) => {
            cx.fill(r, i.radius * v.zoom, cx.theme.track);
            let ink = cx.theme.outline.alpha(0.5);
            let (a, b) = ([r.x, r.y], [r.x + r.w, r.y + r.h]);
            let (c, d) = ([b[0], a[1]], [a[0], b[1]]);
            cx.with_clip(r, |cx| {
                for (from, to) in [(a, b), (c, d)] {
                    // Clear of the rounded corners and the name.
                    let ends = [(0.08, 0.35), (0.65, 0.92)];
                    for (t0, t1) in ends {
                        let part = [lerp(from, to, t0), lerp(from, to, t1)];
                        cx.path(&Path::stroke(&part, Stroke::round(1.5)), ink);
                    }
                }
            });
            name(cx, &item.name, r);
        }
        Kind::Button(b) => push(cx, b, r, v.zoom),
        Kind::Slot(_) => {
            cx.fill(r, 0.0, cx.theme.accent.alpha(0.08));
            dashed(cx, r, cx.theme.accent);
            name(cx, &item.name, r);
        }
    }
}

/// `t` along `s`, measured at zoom 1 as the exported code does.
fn caption(cx: &mut PaintCx, s: &Outline, t: &Caption, v: View) {
    let mut line = flatten(&s.drawn());
    if t.flip {
        line.reverse();
    }
    let font = if t.bold { Font::BOLD } else { Font::DEFAULT };
    let spare = length(&line) - cx.measure(&t.text, font, t.size, None).width;
    let origin = (
        (spare * t.align.share() + t.shift) * v.zoom,
        -t.lift * v.zoom,
    );
    let line: Vec<Point> = line.into_iter().map(|p| v.to_screen(p)).collect();
    let color = t.color.color(cx.theme);
    cx.text_along(&t.text, font, t.size * v.zoom, color, &line, origin);
}

/// `s` in the middle of `r`, if it fits.
fn name(cx: &mut PaintCx, s: &str, r: Rect) {
    let s = cx.truncate(s, Font::DEFAULT, 12.0, r.w - 8.0, 1);
    let l = cx.measure(&s, Font::DEFAULT, 12.0, None);
    if l.height <= r.h && l.width <= r.w {
        let at = (r.x + (r.w - l.width) / 2.0, r.y + (r.h - l.height) / 2.0);
        cx.text(&s, Font::DEFAULT, 12.0, cx.theme.muted, None, at);
    }
}

/// The lines break as at zoom 1, whatever the zoom rounds to.
fn label(cx: &mut PaintCx, t: &Label, r: Rect, zoom: f32) {
    let font = if t.bold { Font::BOLD } else { Font::DEFAULT };
    let text = cx.text_engine();
    let max = Some(t.frame.w + 1.0);
    let lines = text.wrap(&t.text, font, t.size, max).lines;
    let ascent = text.ascent(font, t.size);
    let widest = cx.measure(&t.text, font, t.size, max).width;
    // Layout puts boxes on whole px.
    let left = match t.align {
        Align::Start => 0.0,
        Align::Center => ((t.frame.w - widest) / 2.0).round(),
        Align::End => (t.frame.w - widest).round(),
    };
    let color = t.color.color(cx.theme);
    for l in lines {
        let at = (r.x + left * zoom, r.y + (l.baseline - ascent) * zoom);
        cx.text(&t.text[l.range], font, t.size * zoom, color, None, at);
    }
}

fn push(cx: &mut PaintCx, b: &Push, r: Rect, zoom: f32) {
    let radius = b.radius * zoom;
    if b.color.percent == 100 {
        cx.shadow(r, radius, Elevation::Low);
    }
    cx.fill(r, radius, b.color.color(cx.theme));
    let solid = b.color.solid(cx.theme);
    // What dfui's button writes on its roles and on any other color.
    let ink = match b.color.ink {
        crate::doc::Ink::Role(Role::Accent) => cx.theme.on_accent,
        crate::doc::Ink::Role(Role::Danger) => cx.theme.on_danger,
        crate::doc::Ink::Role(Role::Inverse | Role::Ink | Role::Muted) => cx.theme.on_inverse,
        crate::doc::Ink::Role(_) => cx.theme.ink,
        crate::doc::Ink::Rgb(_) => solid.readable(Color::BLACK, Color::WHITE),
    };
    let l = cx.measure(&b.text, Font::DEFAULT, 16.0, None);
    let middle = |from: f32, len: f32, l: f32| from + ((len - l) / 2.0).round() * zoom;
    let at = (
        middle(r.x, b.frame.w, l.width),
        middle(r.y, b.frame.h, l.height),
    );
    let ink = ink.alpha(b.color.opacity());
    cx.text(&b.text, Font::DEFAULT, 16.0 * zoom, ink, None, at);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizing_keeps_the_opposite_side() {
        let r = Rect::new(10.0, 10.0, 40.0, 20.0);
        assert_eq!(
            resized(r, [1, 0], [70.0, 99.0], false),
            Rect::new(10.0, 10.0, 60.0, 20.0)
        );
        assert_eq!(
            resized(r, [-1, -1], [0.0, 0.0], false),
            Rect::new(0.0, 0.0, 50.0, 30.0)
        );
        assert_eq!(resized(r, [-1, 0], [90.0, 0.0], false).w, 1.0);
        let square = resized(r, [-1, -1], [-30.0, 5.0], true);
        assert_eq!(square, Rect::new(-30.0, -10.0, 80.0, 40.0));
    }
}
