//! The editor's state and what can be done to it, apart from any widget.

use std::path::{Path, PathBuf};

use dfui::Bitmap;
use dfui::path::Point;
use dfui::{Rect, Role};

use crate::doc::{
    Align, Document, Frame, Item, Kind, Label, Layer, Line, Node, Outline, Paint, Picture, Push,
    Reference,
};
use crate::export;

/// Grid that things snap to, document px.
pub const GRID: f32 = 4.0;
/// How near an edge pulls, screen px.
const PULL: f32 = 6.0;
const HISTORY: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    /// Each click adds a node to the selected line.
    Pen,
}

/// What the palette offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    Line,
    Text,
    Image,
    Button,
    Slot,
}

pub const PARTS: [Part; 9] = [
    Part::Rectangle,
    Part::Ellipse,
    Part::Polygon,
    Part::Star,
    Part::Line,
    Part::Text,
    Part::Image,
    Part::Button,
    Part::Slot,
];

/// Where the document is on screen: scale, and its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
}

impl View {
    pub fn to_screen(self, p: Point) -> Point {
        [self.x + p[0] * self.zoom, self.y + p[1] * self.zoom]
    }
    pub fn to_doc(self, p: Point) -> Point {
        [(p[0] - self.x) / self.zoom, (p[1] - self.y) / self.zoom]
    }
    pub fn rect(self, r: Rect) -> Rect {
        let [x, y] = self.to_screen([r.x, r.y]);
        Rect::new(x, y, r.w * self.zoom, r.h * self.zoom)
    }
}

/// Where a dragged item or layer would land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// In the layer at this index, below the item at this index.
    Item(usize, usize),
    /// The layer order's index.
    Layer(usize),
}

#[derive(Default)]
pub struct Editor {
    pub doc: Document,
    /// Where it was opened from or saved to.
    pub path: Option<PathBuf>,
    /// A file dialog is open.
    pub picking: bool,
    /// The layer that takes new items, by id.
    pub layer: u64,
    pub selected: Option<u64>,
    /// Selected node of the selected shape, which also picks the segment
    /// that leaves it.
    pub node: Option<usize>,
    /// Further nodes picked with Shift, without `node`.
    more: Vec<usize>,
    pub tool: Tool,
    pub snap: bool,
    /// Set once the user zooms or pans; the document fits the stage before.
    pub view: Option<View>,
    /// The stage's box in the window, as last painted.
    pub stage: Rect,
    /// A part being dragged from the palette, and the pointer.
    pub ghost: Option<(Part, Point)>,
    /// Lines the dragged thing is aligned to, x and y, document px.
    pub guides: (Option<f32>, Option<f32>),
    pub message: String,
    /// Shows the editor, and so the document, in the dark theme.
    pub dark: bool,
    /// Shows the components see-through, over the reference image.
    pub faded: bool,
    /// Leaves out the reference image.
    pub unreferenced: bool,
    /// The reference image, and the file it was read from.
    picture: Option<(PathBuf, Option<Bitmap>)>,
    saved: Document,
    undo: Vec<Document>,
    redo: Vec<Document>,
    /// What the last edit was; edits of one tag undo together.
    tag: String,
}

impl Editor {
    pub fn new(doc: Document, path: Option<PathBuf>) -> Editor {
        let mut e = Editor {
            layer: doc.layers.last().map_or(0, |l| l.id),
            saved: doc.clone(),
            doc,
            path,
            snap: true,
            ..Editor::default()
        };
        e.look();
        e
    }

    /// Reads the reference image if it is another one than before.
    fn look(&mut self) {
        let path = self.doc.reference.as_ref().map(|r| r.path.clone());
        if self.picture.as_ref().map(|p| &p.0) == path.as_ref() {
            return;
        }
        self.picture = path.map(|path| {
            let bitmap = read_image(&path);
            if let Err(why) = &bitmap {
                self.message = why.clone();
            }
            (path, bitmap.ok())
        });
    }

    /// The reference image, unless there is none or it can't be read.
    pub fn picture(&self) -> Option<&Bitmap> {
        self.picture.as_ref()?.1.as_ref()
    }

    /// Puts the image at `path` under the drawing, as large as fits the page.
    pub fn refer(&mut self, path: PathBuf) {
        let bitmap = match read_image(&path) {
            Ok(b) => b,
            Err(why) => return self.message = why,
        };
        let (w, h) = (bitmap.width() as f32, bitmap.height() as f32);
        self.picture = Some((path.clone(), Some(bitmap)));
        self.unreferenced = false;
        self.seal();
        self.edit("reference", |d| {
            let (w, h) = match d.width * h <= d.height * w {
                true => (d.width, d.width * h / w),
                false => (d.height * w / h, d.height),
            };
            let frame = Frame::new((d.width - w) / 2.0, (d.height - h) / 2.0, w, h);
            let percent = d.reference.as_ref().map_or(50, |r| r.percent);
            d.reference = Some(Reference {
                path,
                frame,
                percent,
            });
        });
        self.seal();
    }

    /// Gives the page the reference image's shape at its present width, with
    /// the image filling it.
    pub fn match_page(&mut self) {
        self.seal();
        self.edit("match page", |d| {
            if let Some(r) = &mut d.reference {
                d.height = (d.width * r.frame.h / r.frame.w).round().max(1.0);
                r.frame = Frame::new(0.0, 0.0, d.width, d.height);
            }
        });
        self.seal();
    }

    pub fn edit_reference(&mut self, tag: &str, f: impl FnOnce(&mut Reference)) {
        self.edit(tag, |d| {
            if let Some(r) = &mut d.reference {
                f(r);
            }
        });
    }

    pub fn dirty(&self) -> bool {
        self.doc != self.saved
    }

    /// Changes the document; one undo takes back all edits in a row that
    /// share a `tag`.
    pub fn edit(&mut self, tag: &str, f: impl FnOnce(&mut Document)) {
        let before = self.doc.clone();
        f(&mut self.doc);
        if self.doc == before {
            return;
        }
        if self.tag != tag || self.undo.is_empty() {
            self.undo.push(before);
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
            self.tag = tag.into();
        }
        self.redo.clear();
        self.message.clear();
    }

    /// Ends a run of edits: the next one has an undo step of its own.
    pub fn seal(&mut self) {
        self.tag.clear();
        self.guides = (None, None);
    }

    pub fn can_undo(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    pub fn undo(&mut self) {
        if let Some(d) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, d));
            self.settle();
        }
    }

    pub fn redo(&mut self) {
        if let Some(d) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, d));
            self.settle();
        }
    }

    /// Drops what refers to things the document no longer has.
    fn settle(&mut self) {
        self.seal();
        self.look();
        if self.selected.is_some_and(|id| self.doc.item(id).is_none()) {
            self.selected = None;
        }
        let nodes = self.shape().map_or(0, |s| s.nodes.len());
        self.node = self.node.filter(|n| *n < nodes);
        self.more.retain(|n| *n < nodes);
        if !self.doc.layers.iter().any(|l| l.id == self.layer) {
            self.layer = self.doc.layers.last().map_or(0, |l| l.id);
        }
    }

    pub fn item(&self) -> Option<&Item> {
        self.doc.item(self.selected?)
    }

    pub fn shape(&self) -> Option<&Outline> {
        self.item()?.shape()
    }

    pub fn edit_item(&mut self, tag: &str, f: impl FnOnce(&mut Item)) {
        if let Some(id) = self.selected {
            self.edit(&format!("{tag} {id}"), |d| {
                if let Some(i) = d.item_mut(id) {
                    f(i);
                }
            });
        }
    }

    pub fn edit_shape(&mut self, tag: &str, f: impl FnOnce(&mut Outline)) {
        self.edit_item(tag, |i| {
            if let Some(s) = i.shape_mut() {
                f(s);
            }
        });
    }

    pub fn select(&mut self, id: Option<u64>) {
        if self.selected != id {
            self.seal();
            self.pick_node(None);
        }
        self.selected = id;
        if let Some((l, _)) = id.and_then(|id| self.doc.place(id)) {
            self.layer = self.doc.layers[l].id;
        }
    }

    /// Selects node `n` alone, or none.
    pub fn pick_node(&mut self, n: Option<usize>) {
        self.seal();
        self.node = n;
        self.more.clear();
    }

    /// Adds node `n` to the selected ones, or takes it out.
    pub fn toggle_node(&mut self, n: usize) {
        let mut nodes = self.nodes();
        match nodes.iter().position(|i| *i == n) {
            Some(i) => {
                nodes.remove(i);
            }
            None => nodes.insert(0, n),
        }
        self.pick_node(nodes.first().copied());
        self.more = nodes.into_iter().skip(1).collect();
    }

    /// Makes `n`, one of the selected nodes, the one the others follow.
    pub fn lead_node(&mut self, n: usize) {
        if !self.nodes().contains(&n) {
            return self.pick_node(Some(n));
        }
        self.toggle_node(n);
        self.toggle_node(n);
    }

    /// The selected nodes, the last one picked first.
    pub fn nodes(&self) -> Vec<usize> {
        self.node
            .into_iter()
            .chain(self.more.iter().copied())
            .collect()
    }

    /// Rounds the selected corners, or `all` of them.
    pub fn round(&mut self, all: bool, radius: f32) {
        let picked = self.nodes();
        let tag = if all { "round all" } else { "round" };
        self.edit_shape(tag, |s| {
            for (i, n) in s.nodes.iter_mut().enumerate() {
                if all || picked.contains(&i) {
                    n.round = radius;
                }
            }
        });
    }

    /// The layer new items go to: the chosen one, unless it is hidden or
    /// locked.
    fn target(&self) -> Result<usize, String> {
        let layers = &self.doc.layers;
        let i = layers.iter().position(|l| l.id == self.layer);
        match i.map(|i| (i, &layers[i])) {
            Some((_, l)) if l.locked => Err(format!("{} is locked", l.name)),
            Some((_, l)) if l.hidden => Err(format!("{} is hidden", l.name)),
            Some((i, _)) => Ok(i),
            None => Err("Pick a layer first".into()),
        }
    }

    fn insert(&mut self, name: &str, kind: Kind) {
        let layer = match self.target() {
            Ok(l) => l,
            Err(why) => return self.message = why,
        };
        let item = Item {
            id: self.doc.free_id(),
            name: self.doc.free_name(name),
            kind,
        };
        let id = item.id;
        self.seal();
        self.edit("add", |d| d.layers[layer].items.push(item));
        self.seal();
        self.select(Some(id));
        self.tool = Tool::Select;
    }

    /// Adds `part` centered on `at`, or on the document's middle.
    pub fn add(&mut self, part: Part, at: Option<Point>) {
        let c = at.unwrap_or([self.doc.width / 2.0, self.doc.height / 2.0]);
        let (w, h) = part.size();
        let r = Rect::new(
            self.to_grid(c[0] - w / 2.0),
            self.to_grid(c[1] - h / 2.0),
            w,
            h,
        );
        self.insert(part.name(), part.kind(r));
    }

    pub fn to_grid(&self, v: f32) -> f32 {
        match self.snap {
            true => (v / GRID).round() * GRID,
            false => v,
        }
    }

    pub fn duplicate(&mut self) {
        if let Some(mut item) = self.item().cloned() {
            let mut r = item.bounds();
            (r.x, r.y) = (r.x + 4.0 * GRID, r.y + 4.0 * GRID);
            item.set_bounds(r);
            self.insert(&item.name, item.kind);
        }
    }

    /// Removes the selected nodes, or the item without one.
    pub fn delete(&mut self) {
        let mut nodes = self.nodes();
        if !nodes.is_empty() {
            let mut gone = true;
            // From the last one, as removing a node moves those after it.
            nodes.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
            self.seal();
            self.edit_shape("remove node", |s| {
                for n in nodes {
                    gone &= s.remove(n);
                }
            });
            self.settle();
            self.seal();
            match gone {
                true => self.pick_node(None),
                false => self.message = "A shape keeps three points, a line two".into(),
            }
        } else if let Some(id) = self.selected {
            self.seal();
            self.edit("delete", |d| {
                for l in &mut d.layers {
                    l.items.retain(|i| i.id != id);
                }
            });
            self.settle();
        }
    }

    /// Moves the selected nodes, or the item without one.
    pub fn nudge(&mut self, dx: f32, dy: f32) {
        if self.node.is_some() {
            return self.move_nodes("nudge", dx, dy);
        }
        self.edit_item("nudge", |i| {
            let r = i.bounds();
            i.set_bounds(Rect::new(r.x + dx, r.y + dy, r.w, r.h));
        });
    }

    pub fn move_nodes(&mut self, tag: &str, dx: f32, dy: f32) {
        let picked = self.nodes();
        self.edit_shape(tag, |s| {
            for n in picked {
                if let Some(n) = s.nodes.get_mut(n) {
                    n.at = [n.at[0] + dx, n.at[1] + dy];
                }
            }
        });
    }

    /// Adds a node to the line being drawn at `p`, starting one if there is
    /// none; a click on its first node closes it. Returns the node to drag.
    pub fn pen(&mut self, p: Point, reach: f32) -> Option<usize> {
        let end = self.node.map(|n| n + 1);
        let drawing = self
            .shape()
            .is_some_and(|s| !s.closed && end == Some(s.nodes.len()));
        if !drawing {
            let line = Outline {
                nodes: vec![Node::new(p[0], p[1])],
                closed: false,
                fill: None,
                line: Some(Line::new(Paint::role(Role::Accent), 2.0)),
                text: None,
            };
            let before = self.selected;
            self.insert("Path", Kind::Shape(line));
            self.tool = Tool::Pen;
            self.pick_node((self.selected != before).then_some(0));
            return self.node;
        }
        let nodes = &self.shape()?.nodes;
        let (n, first) = (nodes.len(), nodes[0].at);
        self.seal();
        if n > 2 && crate::doc::distance(first, p) <= reach {
            self.edit_shape("close", |s| {
                s.closed = true;
                s.fill = Some(Paint {
                    percent: 20,
                    ..Paint::role(Role::Accent)
                });
            });
            self.finish();
            return None;
        }
        self.edit_shape("draw", |s| s.nodes.push(Node::new(p[0], p[1])));
        self.pick_node(Some(n));
        self.node
    }

    /// Puts the pen down; a line of one node is dropped.
    pub fn finish(&mut self) {
        self.seal();
        self.tool = Tool::Select;
        self.pick_node(None);
        if self.shape().is_some_and(|s| s.nodes.len() < 2) {
            self.delete();
        }
    }

    /// `r` moved to line up with the grid, or with an edge or middle of the
    /// artboard or another item within reach, which sets the guides.
    pub fn align(&mut self, id: u64, r: Rect) -> Rect {
        self.guides = (None, None);
        if !self.snap {
            return r;
        }
        let page = Rect::new(0.0, 0.0, self.doc.width, self.doc.height);
        let others: Vec<Rect> = (self.doc.layers.iter().filter(|l| !l.hidden))
            .flat_map(|l| &l.items)
            .filter(|i| i.id != id)
            .map(Item::bounds)
            .chain([page])
            .collect();
        let reach = PULL / self.zoom();
        let lines = |f: fn(&Rect) -> (f32, f32)| {
            let spans = others.iter().map(f);
            spans
                .flat_map(|(a, len)| [a, a + len / 2.0, a + len])
                .collect::<Vec<f32>>()
        };
        let pull = |at: f32, len: f32, lines: Vec<f32>| {
            let own = [at, at + len / 2.0, at + len];
            let near = lines
                .iter()
                .flat_map(|l| own.map(|o| (l - o, *l)))
                .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
            match near {
                Some((d, l)) if d.abs() <= reach => (at + d, Some(l)),
                _ => ((at / GRID).round() * GRID, None),
            }
        };
        let (x, gx) = pull(r.x, r.w, lines(|r| (r.x, r.w)));
        let (y, gy) = pull(r.y, r.h, lines(|r| (r.y, r.h)));
        self.guides = (gx, gy);
        Rect::new(x, y, r.w, r.h)
    }

    /// `p` on the grid, or level with another node of the selected shape.
    pub fn align_node(&mut self, node: usize, p: Point) -> Point {
        self.guides = (None, None);
        if !self.snap {
            return p;
        }
        let reach = PULL / self.zoom();
        let nodes = self.shape().map(|s| s.nodes.clone()).unwrap_or_default();
        // Those that move along are nothing to line up with.
        let moving = self.nodes();
        let axis = |k: usize| {
            let others = nodes
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != node && !moving.contains(i));
            let near = others
                .map(|(_, n)| n.at[k])
                .min_by(|a, b| (a - p[k]).abs().total_cmp(&(b - p[k]).abs()));
            match near.filter(|v| (v - p[k]).abs() <= reach) {
                Some(v) => (v, Some(v)),
                None => ((p[k] / GRID).round() * GRID, None),
            }
        };
        let ((x, gx), (y, gy)) = (axis(0), axis(1));
        self.guides = (gx, gy);
        [x, y]
    }

    /// The topmost item under `p` in a layer that shows and isn't locked.
    pub fn pick(&self, p: Point, slack: f32) -> Option<u64> {
        let layers = self.doc.layers.iter().rev();
        layers
            .filter(|l| !l.hidden && !l.locked)
            .flat_map(|l| l.items.iter().rev())
            .find(|i| i.hit(p, slack))
            .map(|i| i.id)
    }

    /// Whether the selected item may be edited on the stage.
    pub fn editable(&self) -> bool {
        let place = self.selected.and_then(|id| self.doc.place(id));
        place.is_some_and(|(l, _)| !self.doc.layers[l].locked && !self.doc.layers[l].hidden)
    }

    pub fn add_layer(&mut self) {
        let id = self.doc.free_id();
        let at = self.doc.layers.iter().position(|l| l.id == self.layer);
        let at = at.map_or(self.doc.layers.len(), |i| i + 1);
        let name = format!("Layer {}", self.doc.layers.len() + 1);
        self.seal();
        self.edit("add layer", |d| d.layers.insert(at, Layer::new(id, &name)));
        self.seal();
        self.select(None);
        self.layer = id;
    }

    /// Removes the chosen layer with its items; one always stays.
    pub fn delete_layer(&mut self) {
        if self.doc.layers.len() < 2 {
            self.message = "A document keeps one layer".into();
            return;
        }
        let id = self.layer;
        self.seal();
        self.edit("delete layer", |d| d.layers.retain(|l| l.id != id));
        self.settle();
    }

    /// Moves an item or a layer, by id, to `spot`.
    pub fn put(&mut self, id: u64, spot: Spot) {
        self.seal();
        self.edit("arrange", |d| match spot {
            Spot::Item(layer, at) => {
                let Some((from, i)) = d.place(id) else { return };
                let item = d.layers[from].items.remove(i);
                // Taking it out moved what lay above it down.
                let at = at - usize::from(from == layer && i < at);
                let items = &mut d.layers[layer].items;
                items.insert(at.min(items.len()), item);
            }
            Spot::Layer(at) => {
                let Some(from) = d.layers.iter().position(|l| l.id == id) else {
                    return;
                };
                let layer = d.layers.remove(from);
                let at = at - usize::from(from < at);
                d.layers.insert(at.min(d.layers.len()), layer);
            }
        });
        self.seal();
        if matches!(spot, Spot::Item(..)) {
            self.select(Some(id));
        }
    }

    /// The document in the middle of a stage at `r`, as large as it fits.
    fn fitted(&self, r: Rect) -> View {
        let (w, h) = (self.doc.width.max(1.0), self.doc.height.max(1.0));
        let fit = ((r.w - 64.0) / w).min((r.h - 64.0) / h);
        let zoom = fit.clamp(0.1, 4.0);
        View {
            zoom,
            x: r.x + (r.w - w * zoom) / 2.0,
            y: r.y + (r.h - h * zoom) / 2.0,
        }
    }

    pub fn view(&self) -> View {
        self.view.unwrap_or_else(|| self.fitted(self.stage))
    }

    pub fn zoom(&self) -> f32 {
        self.view().zoom
    }

    /// Scales the view by `k` around the screen point `p`.
    pub fn zoom_by(&mut self, k: f32, p: Point) {
        let v = self.view();
        let zoom = (v.zoom * k).clamp(0.1, 16.0);
        let k = zoom / v.zoom;
        self.view = Some(View {
            zoom,
            x: p[0] + (v.x - p[0]) * k,
            y: p[1] + (v.y - p[1]) * k,
        });
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        let v = self.view();
        self.view = Some(View {
            x: v.x + dx,
            y: v.y + dy,
            ..v
        });
    }

    /// Shows another document, with a history of its own.
    pub fn show(&mut self, doc: Document, path: Option<PathBuf>) {
        *self = Editor {
            snap: self.snap,
            dark: self.dark,
            stage: self.stage,
            ..Editor::new(doc, path)
        };
    }

    /// Opens the drawing at `path`, or says why it can't.
    pub fn load(&mut self, path: PathBuf) {
        match Document::read(&path) {
            Ok(doc) => self.show(doc, Some(path)),
            Err(why) => self.message = why,
        }
    }

    /// Writes the document to `path`, its file from now on, and the Rust
    /// module beside it.
    pub fn save_to(&mut self, path: PathBuf) {
        let code = path.with_extension("rs");
        let done = writable(&path, &code).and_then(|()| {
            std::fs::write(&path, self.doc.written(&path))
                .and_then(|()| std::fs::write(&code, export::export(&self.doc)))
                .map_err(|e| e.to_string())
        });
        self.message = match done {
            Ok(()) => {
                let message = format!("Saved {} and {}", path.display(), code.display());
                self.saved = self.doc.clone();
                self.path = Some(path);
                message
            }
            Err(e) => format!("Couldn't save {}: {e}", path.display()),
        };
    }
}

fn read_image(path: &Path) -> Result<Bitmap, String> {
    // By its contents: a screenshot's extension may be wrong.
    let image = image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|e| e.to_string())
        .and_then(|r| r.decode().map_err(|e| e.to_string()))
        .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let (w, h) = (image.width(), image.height());
    Ok(Bitmap::from_rgba8(w, h, image.into_rgba8().into_raw()))
}

/// Whether the module can go to `code` without replacing the document or
/// code that someone wrote.
fn writable(path: &Path, code: &Path) -> Result<(), String> {
    if path == code {
        return Err("name it something other than .rs".into());
    }
    match std::fs::read_to_string(code) {
        Ok(old) if !old.lines().next().is_some_and(|l| l.contains(export::MARK)) => {
            Err(format!("{} isn't from the composer", code.display()))
        }
        _ => Ok(()),
    }
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Part::Rectangle => "Rectangle",
            Part::Ellipse => "Ellipse",
            Part::Polygon => "Polygon",
            Part::Star => "Star",
            Part::Line => "Line",
            Part::Text => "Text",
            Part::Image => "Image",
            Part::Button => "Button",
            Part::Slot => "Slot",
        }
    }

    pub fn size(self) -> (f32, f32) {
        match self {
            Part::Rectangle => (160.0, 100.0),
            Part::Ellipse | Part::Star | Part::Polygon => (120.0, 120.0),
            Part::Line => (160.0, 0.0),
            Part::Text => (160.0, 24.0),
            Part::Image | Part::Slot => (160.0, 120.0),
            Part::Button => (120.0, 40.0),
        }
    }

    /// The part as it starts out, in the box `r`.
    pub fn kind(self, r: Rect) -> Kind {
        let frame = Frame::from(r);
        let ring = |n: usize, radius: fn(usize) -> f32| -> Vec<Node> {
            (0..n)
                .map(|i| {
                    let turn = std::f32::consts::TAU * i as f32 / n as f32;
                    let k = radius(i);
                    Node::new(
                        r.x + r.w / 2.0 * (1.0 + k * turn.sin()),
                        r.y + r.h / 2.0 * (1.0 - k * turn.cos()),
                    )
                })
                .collect()
        };
        let area = |nodes| {
            Kind::Shape(Outline {
                nodes,
                closed: true,
                fill: Some(Paint::role(Role::Selected)),
                line: Some(Line::new(Paint::role(Role::Accent), 2.0)),
                text: None,
            })
        };
        match self {
            Part::Rectangle => area(vec![
                Node::new(r.x, r.y),
                Node::new(r.x + r.w, r.y),
                Node::new(r.x + r.w, r.y + r.h),
                Node::new(r.x, r.y + r.h),
            ]),
            Part::Ellipse => {
                // Eight arcs, whose control points lie where the tangents meet.
                let mut nodes = ring(8, |_| 1.0);
                let half = std::f32::consts::PI / 8.0;
                for (i, n) in nodes.iter_mut().enumerate() {
                    let turn = half * (2 * i + 1) as f32;
                    let k = 1.0 / half.cos();
                    n.bend = Some([
                        r.x + r.w / 2.0 * (1.0 + k * turn.sin()),
                        r.y + r.h / 2.0 * (1.0 - k * turn.cos()),
                    ]);
                }
                area(nodes)
            }
            Part::Polygon => area(ring(6, |_| 1.0)),
            Part::Star => area(ring(10, |i| if i % 2 == 0 { 1.0 } else { 0.45 })),
            Part::Line => Kind::Shape(Outline {
                nodes: vec![Node::new(r.x, r.y), Node::new(r.x + r.w, r.y)],
                closed: false,
                fill: None,
                line: Some(Line::new(Paint::role(Role::Accent), 2.0)),
                text: None,
            }),
            Part::Text => Kind::Text(Label {
                frame,
                text: "Text".into(),
                size: 16.0,
                bold: false,
                align: Align::Start,
                color: Paint::role(Role::Ink),
                bound: false,
            }),
            Part::Image => Kind::Image(Picture { frame, radius: 8.0 }),
            Part::Button => Kind::Button(Push {
                frame,
                text: "Button".into(),
                radius: 8.0,
                color: Paint::role(Role::Accent),
            }),
            Part::Slot => Kind::Slot(frame),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(), None);
        e.stage = Rect::new(0.0, 0.0, 500.0, 600.0);
        e
    }

    #[test]
    fn parts_go_to_the_chosen_layer_unless_it_is_locked() {
        let mut e = editor();
        e.layer = 1;
        e.add(Part::Star, None);
        assert_eq!(e.doc.layers[0].items.len(), 1);
        e.edit("lock", |d| d.layers[0].locked = true);
        e.add(Part::Text, None);
        assert_eq!(e.doc.layers[0].items.len(), 1);
        assert_eq!(e.message, "Decoration is locked");
    }

    #[test]
    fn one_undo_takes_back_a_run_of_edits() {
        let mut e = editor();
        e.add(Part::Rectangle, None);
        let placed = e.doc.clone();
        for _ in 0..5 {
            e.nudge(1.0, 0.0);
        }
        e.undo();
        assert_eq!(e.doc, placed);
        e.undo();
        assert_eq!((e.doc.clone(), e.selected), (Document::new(), None));
        e.redo();
        e.redo();
        assert_eq!(
            e.doc.layers[1].items[0].bounds().x,
            placed.layers[1].items[0].bounds().x + 5.0
        );
        assert!(!e.can_undo().1);
    }

    #[test]
    fn the_pen_draws_closes_and_drops_a_single_point() {
        let mut e = editor();
        for p in [[10.0, 10.0], [90.0, 10.0], [50.0, 80.0], [11.0, 11.0]] {
            e.pen(p, 4.0);
        }
        let s = e.shape().unwrap();
        assert!(s.closed && s.nodes.len() == 3);
        assert_eq!(e.tool, Tool::Select);
        e.select(None);
        e.pen([5.0, 5.0], 4.0);
        e.finish();
        assert_eq!(e.doc.layers[1].items.len(), 1);
    }

    #[test]
    fn items_move_between_layers_and_layers_between_each_other() {
        let mut e = editor();
        for _ in 0..3 {
            e.add(Part::Text, None);
        }
        let ids = |e: &Editor, l: usize| {
            e.doc.layers[l]
                .items
                .iter()
                .map(|i| i.id)
                .collect::<Vec<_>>()
        };
        let all = ids(&e, 1);
        e.put(all[0], Spot::Item(1, 3));
        assert_eq!(ids(&e, 1), [all[1], all[2], all[0]]);
        e.put(all[2], Spot::Item(0, 0));
        assert_eq!(
            (ids(&e, 0), ids(&e, 1)),
            (vec![all[2]], vec![all[1], all[0]])
        );
        assert_eq!(e.layer, 1, "the item's new layer is the chosen one");
        e.put(1, Spot::Layer(2));
        assert_eq!(e.doc.layers[1].id, 1);
    }

    #[test]
    fn several_corners_are_picked_rounded_and_removed() {
        let mut e = editor();
        e.add(Part::Polygon, None);
        let radii = |e: &Editor| {
            e.shape()
                .unwrap()
                .nodes
                .iter()
                .map(|n| n.round)
                .collect::<Vec<_>>()
        };
        e.toggle_node(1);
        e.toggle_node(4);
        e.toggle_node(5);
        e.toggle_node(4);
        assert_eq!(e.nodes(), [5, 1]);
        e.round(false, 8.0);
        assert_eq!(radii(&e), [0.0, 8.0, 0.0, 0.0, 0.0, 8.0]);
        e.round(true, 3.0);
        assert_eq!(radii(&e), [3.0; 6]);
        e.undo();
        assert_eq!(radii(&e)[0], 0.0);
        e.delete();
        assert_eq!((radii(&e), e.nodes()), (vec![0.0; 4], vec![]));
    }

    #[test]
    fn a_dragged_box_lines_up_with_others() {
        let mut e = editor();
        e.add(Part::Image, Some([200.0, 200.0]));
        let other = e.item().unwrap().bounds();
        let r = e.align(99, Rect::new(other.x + 2.0, 31.0, 50.0, 20.0));
        assert_eq!((r.x, r.y), (other.x, 32.0));
        assert_eq!(e.guides, (Some(other.x), None));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let mut e = editor();
        let p = [120.0, 90.0];
        let before = e.view().to_doc(p);
        e.zoom_by(3.0, p);
        let after = e.view().to_doc(p);
        assert!(crate::doc::distance(before, after) < 1e-3);
    }

    #[test]
    fn saving_keeps_code_the_composer_did_not_write() {
        let dir = std::env::temp_dir().join(format!("dfui-composer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, code) = (dir.join("main.json"), dir.join("main.rs"));
        let mut e = editor();
        e.add(Part::Star, None);
        std::fs::write(&code, "fn main() {}\n").unwrap();
        e.save_to(path.clone());
        assert!(
            e.message.contains("isn't from the composer"),
            "{}",
            e.message
        );
        assert!(e.dirty() && e.path.is_none() && !path.exists());
        e.save_to(code.clone());
        assert_eq!(std::fs::read_to_string(&code).unwrap(), "fn main() {}\n");
        std::fs::remove_file(&code).unwrap();
        e.save_to(path.clone());
        // Over its own code, too.
        e.save_to(path.clone());
        assert!(!e.dirty() && e.path == Some(path.clone()), "{}", e.message);

        let mut other = editor();
        other.dark = true;
        other.load(path.clone());
        assert!(other.doc == e.doc && other.dark && !other.can_undo().0);
        std::fs::write(&path, "{").unwrap();
        other.load(path);
        assert!(other.doc == e.doc && !other.message.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_reference_moves_with_the_drawing_and_is_not_exported() {
        let dir = std::env::temp_dir().join(format!("dfui-composer-ref-{}", std::process::id()));
        let moved = dir.with_extension("moved");
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::new(100, 200)
            .save(dir.join("shot.png"))
            .unwrap();
        let mut e = editor();
        let plain = export::export(&e.doc);
        e.refer(dir.join("missing.png"));
        assert!(e.doc.reference.is_none() && e.message.contains("missing.png"));
        e.refer(dir.join("shot.png"));
        let frame = |e: &Editor| e.doc.reference.as_ref().unwrap().frame;
        assert_eq!(frame(&e), Frame::new(60.0, 0.0, 240.0, 480.0), "it fits");
        assert_eq!(export::export(&e.doc), plain);
        e.match_page();
        assert_eq!((e.doc.width, e.doc.height), (360.0, 720.0));
        assert_eq!(frame(&e), Frame::new(0.0, 0.0, 360.0, 720.0));
        e.undo();
        e.undo();
        assert!(e.picture().is_none());
        e.redo();
        assert!(e.picture().is_some());

        e.save_to(dir.join("a.json"));
        std::fs::rename(&dir, &moved).unwrap();
        let mut other = editor();
        other.load(moved.join("a.json"));
        assert!(other.picture().is_some(), "{}", other.message);
        std::fs::remove_dir_all(moved).unwrap();
    }
}
