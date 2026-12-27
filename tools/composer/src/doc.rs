//! What is being drawn: layers of shapes and components on an artboard of
//! fixed size, saved as JSON.

use dfui::path::{Point, Quad, Stroke};
use dfui::{Color, Path, Rect, Role, Theme};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// Names the exported struct.
    pub name: String,
    pub width: f32,
    pub height: f32,
    pub background: Option<Paint>,
    /// Bottom first, as they paint.
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Bottom first, as they paint.
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Shape(Outline),
    Text(Label),
    Image(Picture),
    Button(Push),
    /// A box the app fills with an element of its own.
    Slot(Frame),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub frame: Frame,
    pub text: String,
    pub size: f32,
    pub bold: bool,
    pub align: Align,
    pub color: Paint,
    /// The app sets the text; a field of the exported struct.
    pub bound: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub frame: Frame,
    pub radius: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Push {
    pub frame: Frame,
    pub text: String,
    pub radius: f32,
    pub color: Paint,
}

/// A line of nodes, or the area they enclose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    pub nodes: Vec<Node>,
    pub closed: bool,
    pub fill: Option<Paint>,
    pub line: Option<Line>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub at: Point,
    /// Control point of the segment that leaves this node; straight without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<Point>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub color: Paint,
    pub width: f32,
    pub style: Dash,
    /// Length of a dash and of the gap after it.
    pub on: f32,
    pub off: f32,
    pub round: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dash {
    Solid,
    Dashed,
    Dotted,
}

/// A color of the theme or a fixed one, and its opacity. Written "accent",
/// "#3b6fe0" or either with "40%" after it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Paint {
    pub ink: Ink,
    /// 0..=100.
    pub percent: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Role(Role),
    Rgb(u32),
}

/// Theme colors by the name they have in a document and in Rust.
pub const ROLES: [(&str, &str, Role); 14] = [
    ("ink", "Ink", Role::Ink),
    ("muted", "Muted", Role::Muted),
    ("accent", "Accent", Role::Accent),
    ("on_accent", "OnAccent", Role::OnAccent),
    ("selected", "Selected", Role::Selected),
    ("surface", "Surface", Role::Surface),
    ("background", "Background", Role::Background),
    ("track", "Track", Role::Track),
    ("divider", "Divider", Role::Divider),
    ("outline", "Outline", Role::Outline),
    ("inverse", "Inverse", Role::Inverse),
    ("on_inverse", "OnInverse", Role::OnInverse),
    ("danger", "Danger", Role::Danger),
    ("on_danger", "OnDanger", Role::OnDanger),
];

fn is_false(b: &bool) -> bool {
    !b
}

impl Paint {
    pub const fn role(r: Role) -> Paint {
        Paint {
            ink: Ink::Role(r),
            percent: 100,
        }
    }

    pub fn opacity(self) -> f32 {
        f32::from(self.percent) / 100.0
    }

    /// Without the opacity.
    pub fn solid(self, theme: &Theme) -> Color {
        match self.ink {
            Ink::Role(r) => theme.color(r),
            Ink::Rgb(c) => Color::hex(c),
        }
    }

    pub fn color(self, theme: &Theme) -> Color {
        self.solid(theme).alpha(self.opacity())
    }
}

impl TryFrom<String> for Paint {
    type Error = String;

    fn try_from(s: String) -> Result<Paint, String> {
        let bad = || format!("{s:?} is not a color: write a role, or #rrggbb, and maybe 40%");
        let mut words = s.split_whitespace();
        let name = words.next().ok_or_else(bad)?;
        let percent = match words.next() {
            Some(p) => p
                .strip_suffix('%')
                .and_then(|p| p.parse().ok())
                .filter(|p| *p <= 100)
                .ok_or_else(bad)?,
            None => 100,
        };
        let ink = match name.strip_prefix('#') {
            Some(hex) if hex.len() == 6 => {
                Ink::Rgb(u32::from_str_radix(hex, 16).map_err(|_| bad())?)
            }
            Some(_) => return Err(bad()),
            None => {
                let role = ROLES.iter().find(|r| r.0 == name).ok_or_else(bad)?;
                Ink::Role(role.2)
            }
        };
        match words.next() {
            Some(_) => Err(bad()),
            None => Ok(Paint { ink, percent }),
        }
    }
}

impl From<Paint> for String {
    fn from(p: Paint) -> String {
        let name = match p.ink {
            Ink::Role(r) => ROLES.iter().find(|x| x.2 == r).unwrap().0.to_owned(),
            Ink::Rgb(c) => format!("#{c:06x}"),
        };
        match p.percent {
            100 => name,
            n => format!("{name} {n}%"),
        }
    }
}

impl Frame {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Frame {
        Frame { x, y, w, h }
    }

    pub fn rect(self) -> Rect {
        Rect::new(self.x, self.y, self.w, self.h)
    }
}

impl From<Rect> for Frame {
    fn from(r: Rect) -> Frame {
        Frame::new(r.x, r.y, r.w, r.h)
    }
}

pub fn lerp(a: Point, b: Point, t: f32) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

pub fn distance(a: Point, b: Point) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The point at `t` of a quadratic.
pub fn at([a, c, b]: Quad, t: f32) -> Point {
    lerp(lerp(a, c, t), lerp(c, b, t), t)
}

/// The control point that takes a segment from `a` to `b` through `p` halfway.
fn through(a: Point, p: Point, b: Point) -> Point {
    [0, 1].map(|k| 2.0 * p[k] - (a[k] + b[k]) / 2.0)
}

impl Node {
    pub fn new(x: f32, y: f32) -> Node {
        Node {
            at: [x, y],
            bend: None,
        }
    }
}

impl Line {
    pub fn new(color: Paint, width: f32) -> Line {
        Line {
            color,
            width,
            style: Dash::Solid,
            on: 8.0,
            off: 6.0,
            round: true,
        }
    }

    /// As `Path::outline` takes it; empty for a solid line.
    pub fn pattern(&self) -> Vec<f32> {
        match self.style {
            Dash::Solid => Vec::new(),
            Dash::Dashed => vec![self.on, self.off],
            Dash::Dotted => vec![0.0, self.off],
        }
    }

    pub fn stroke(&self) -> Stroke {
        match self.round || self.style == Dash::Dotted {
            true => Stroke::round(self.width),
            false => Stroke::new(self.width),
        }
    }
}

impl Outline {
    /// Number of segments.
    pub fn segments(&self) -> usize {
        match self.closed {
            true if self.nodes.len() > 1 => self.nodes.len(),
            _ => self.nodes.len().saturating_sub(1),
        }
    }

    /// Segment `i`, from node `i` to the next.
    pub fn segment(&self, i: usize) -> Quad {
        let (a, b) = (self.nodes[i], self.nodes[(i + 1) % self.nodes.len()]);
        [a.at, a.bend.unwrap_or(lerp(a.at, b.at, 0.5)), b.at]
    }

    pub fn quads(&self) -> Vec<Quad> {
        (0..self.segments()).map(|i| self.segment(i)).collect()
    }

    /// The area enclosed, an open line's too, from its end back to its start.
    pub fn area(&self) -> Path {
        let mut quads = self.quads();
        if let (Some(first), Some(last)) = (quads.first(), quads.last())
            && first[0] != last[2]
        {
            let (a, b) = (last[2], first[0]);
            quads.push([a, lerp(a, b, 0.5), b]);
        }
        Path {
            contours: vec![quads],
        }
    }

    /// Bends segment `i` so that it passes `p` halfway; straight when `p` is
    /// within `slack` of the straight line's middle.
    pub fn bend(&mut self, i: usize, p: Point, slack: f32) {
        let [a, _, b] = self.segment(i);
        let straight = distance(p, lerp(a, b, 0.5)) <= slack;
        self.nodes[i].bend = (!straight).then(|| through(a, p, b));
    }

    /// Adds a node at `t` of segment `i` without changing the line; returns
    /// its index.
    pub fn split(&mut self, i: usize, t: f32) -> usize {
        let [a, c, b] = self.segment(i);
        let bent = self.nodes[i].bend.is_some();
        self.nodes[i].bend = bent.then(|| lerp(a, c, t));
        let node = Node {
            at: at([a, c, b], t),
            bend: bent.then(|| lerp(c, b, t)),
        };
        self.nodes.insert(i + 1, node);
        i + 1
    }

    /// Takes node `i` out; the segment that replaces two bent ones still
    /// passes through where it was. Keeps the two or three nodes a line or
    /// an area needs, and returns whether it did remove it.
    pub fn remove(&mut self, i: usize) -> bool {
        let n = self.nodes.len();
        if i >= n || n <= if self.closed { 3 } else { 2 } {
            return false;
        }
        let prev = (i + n - 1) % n;
        let gone = self.nodes[i];
        let inner = self.closed || (i > 0 && i + 1 < n);
        let bent = gone.bend.is_some() || self.nodes[prev].bend.is_some();
        let next = self.nodes[(i + 1) % n].at;
        if inner {
            let a = self.nodes[prev].at;
            self.nodes[prev].bend = bent.then(|| through(a, gone.at, next));
        }
        self.nodes.remove(i);
        if !self.closed
            && let Some(last) = self.nodes.last_mut()
        {
            last.bend = None;
        }
        true
    }

    /// The segment and place on it nearest to `p`, and how far off it is.
    pub fn nearest(&self, p: Point) -> Option<(usize, f32, f32)> {
        const STEPS: usize = 32;
        (0..self.segments())
            .flat_map(|i| (0..=STEPS).map(move |s| (i, s as f32 / STEPS as f32)))
            .map(|(i, t)| {
                // Between two samples the curve is all but straight.
                let q = self.segment(i);
                let (a, b) = (at(q, t), at(q, (t + 1.0 / STEPS as f32).min(1.0)));
                let len = distance(a, b);
                let along = match len > 0.0 {
                    true => {
                        let dot = (p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1]);
                        (dot / (len * len)).clamp(0.0, 1.0)
                    }
                    false => 0.0,
                };
                let t = (t + along / STEPS as f32).min(1.0);
                (i, t, distance(p, lerp(a, b, along)))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
    }

    pub fn encloses(&self, p: Point) -> bool {
        let points = dfui::path::flatten(&self.area().contours[0]);
        let mut winding = 0;
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let side = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
            if a[1] <= p[1] && b[1] > p[1] && side > 0.0 {
                winding += 1;
            } else if a[1] > p[1] && b[1] <= p[1] && side < 0.0 {
                winding -= 1;
            }
        }
        winding != 0
    }

    /// The box around the curves, without the line's width.
    fn bounds(&self) -> Rect {
        let mut points: Vec<Point> = self.nodes.iter().map(|n| n.at).collect();
        for [a, c, b] in self.quads() {
            // Where each axis turns around.
            for k in 0..2 {
                let d = a[k] - 2.0 * c[k] + b[k];
                let t = (a[k] - c[k]) / d;
                if d != 0.0 && (0.0..=1.0).contains(&t) {
                    points.push(at([a, c, b], t));
                }
            }
        }
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &points {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        match points.is_empty() {
            true => Rect::new(0.0, 0.0, 0.0, 0.0),
            false => Rect::new(lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]),
        }
    }

    fn map(&mut self, f: impl Fn(Point) -> Point) {
        for n in &mut self.nodes {
            n.at = f(n.at);
            n.bend = n.bend.map(&f);
        }
    }
}

impl Item {
    pub fn bounds(&self) -> Rect {
        match &self.kind {
            Kind::Shape(s) => s.bounds(),
            Kind::Text(t) => t.frame.rect(),
            Kind::Image(p) => p.frame.rect(),
            Kind::Button(b) => b.frame.rect(),
            Kind::Slot(f) => f.rect(),
        }
    }

    /// Moves and scales the item into `r`; a shape's flat sides stay flat.
    pub fn set_bounds(&mut self, r: Rect) {
        let old = self.bounds();
        match &mut self.kind {
            Kind::Shape(s) => {
                let k = |new: f32, old: f32| if old > 0.0 { new / old } else { 1.0 };
                let (kx, ky) = (k(r.w, old.w), k(r.h, old.h));
                s.map(|[x, y]| [r.x + (x - old.x) * kx, r.y + (y - old.y) * ky]);
            }
            Kind::Text(Label { frame, .. })
            | Kind::Image(Picture { frame, .. })
            | Kind::Button(Push { frame, .. })
            | Kind::Slot(frame) => *frame = r.into(),
        }
    }

    pub fn shape(&self) -> Option<&Outline> {
        match &self.kind {
            Kind::Shape(s) => Some(s),
            _ => None,
        }
    }

    pub fn shape_mut(&mut self) -> Option<&mut Outline> {
        match &mut self.kind {
            Kind::Shape(s) => Some(s),
            _ => None,
        }
    }

    /// Whether a click at `p` takes this item, `slack` px around lines.
    pub fn hit(&self, p: Point, slack: f32) -> bool {
        let Some(s) = self.shape() else {
            return self.bounds().contains(p[0], p[1]);
        };
        let reach = slack + s.line.as_ref().map_or(0.0, |l| l.width / 2.0);
        s.fill.is_some() && s.encloses(p) || s.nearest(p).is_some_and(|n| n.2 <= reach)
    }
}

impl Document {
    pub fn new() -> Document {
        Document {
            name: "Untitled".into(),
            width: 360.0,
            height: 480.0,
            background: Some(Paint::role(Role::Surface)),
            layers: vec![Layer::new(1, "Decoration"), Layer::new(2, "Content")],
        }
    }

    /// An id no layer or item has.
    pub fn free_id(&self) -> u64 {
        let ids = self
            .layers
            .iter()
            .flat_map(|l| l.items.iter().map(|i| i.id).chain([l.id]));
        ids.max().unwrap_or(0) + 1
    }

    pub fn item(&self, id: u64) -> Option<&Item> {
        self.layers
            .iter()
            .flat_map(|l| &l.items)
            .find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.layers
            .iter_mut()
            .flat_map(|l| &mut l.items)
            .find(|i| i.id == id)
    }

    /// Layer and place in it of an item.
    pub fn place(&self, id: u64) -> Option<(usize, usize)> {
        self.layers.iter().enumerate().find_map(|(l, layer)| {
            let i = layer.items.iter().position(|i| i.id == id)?;
            Some((l, i))
        })
    }

    /// `base`, or with the first number after it that no item is named.
    pub fn free_name(&self, base: &str) -> String {
        let taken = |s: &str| {
            self.layers
                .iter()
                .flat_map(|l| &l.items)
                .any(|i| i.name == s)
        };
        std::iter::once(base.to_owned())
            .chain((2..).map(|n| format!("{base} {n}")))
            .find(|s| !taken(s))
            .unwrap()
    }

    pub fn from_json(s: &str) -> Result<Document, String> {
        let doc: Document = serde_json::from_str(s).map_err(|e| e.to_string())?;
        match doc.layers.is_empty() {
            true => Err("the document has no layers".into()),
            false => Ok(doc),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a document is plain data") + "\n"
    }
}

impl Default for Document {
    fn default() -> Document {
        Document::new()
    }
}

impl Layer {
    pub fn new(id: u64, name: &str) -> Layer {
        Layer {
            id,
            name: name.into(),
            hidden: false,
            locked: false,
            items: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Outline {
        let nodes = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        Outline {
            nodes: nodes.map(|[x, y]| Node::new(x, y)).to_vec(),
            closed: true,
            fill: Some(Paint::role(Role::Accent)),
            line: None,
        }
    }

    #[test]
    fn bending_passes_through_the_handle_and_snaps_back() {
        let mut s = square();
        s.bend(0, [5.0, -4.0], 1.0);
        assert_eq!(at(s.segment(0), 0.5), [5.0, -4.0]);
        assert_eq!(s.bounds(), Rect::new(0.0, -4.0, 10.0, 14.0));
        assert!(s.encloses([5.0, -3.0]) && !s.encloses([0.5, -3.0]));
        s.bend(0, [5.0, -0.5], 1.0);
        assert_eq!(s.nodes[0].bend, None);
    }

    #[test]
    fn splitting_keeps_the_line_and_removing_undoes_it() {
        let mut s = square();
        s.bend(3, [-4.0, 5.0], 0.0);
        let (before, quarter) = (s.clone(), at(s.segment(3), 0.25));
        assert_eq!(s.split(3, 0.5), 4);
        let halved = at(s.segment(3), 0.5);
        assert!(distance(quarter, halved) < 1e-4);
        assert!(s.remove(4));
        assert!(distance(at(s.segment(3), 0.5), [-4.0, 5.0]) < 1e-4);
        assert_eq!(s.nodes.len(), before.nodes.len());
        assert!(s.remove(0) && !s.remove(0), "an area keeps three nodes");
    }

    #[test]
    fn an_open_line_loses_its_ends_cleanly() {
        let mut s = square();
        s.closed = false;
        s.bend(2, [5.0, 14.0], 0.0);
        assert!(s.remove(3));
        assert_eq!(s.nodes[2].bend, None);
        assert_eq!(s.segments(), 2);
        assert!(s.remove(0));
        assert!(!s.remove(0));
    }

    #[test]
    fn colors_read_back_as_written() {
        for s in ["accent", "#3b6fe0", "on_danger 40%", "#000000 0%"] {
            assert_eq!(String::from(Paint::try_from(s.to_owned()).unwrap()), s);
        }
        for s in ["", "blue", "#12", "ink 140%", "ink 4", "ink 40% x"] {
            assert!(Paint::try_from(s.to_owned()).is_err(), "{s}");
        }
    }

    #[test]
    fn resizing_scales_the_bends_too() {
        let mut s = square();
        s.bend(0, [5.0, -10.0], 0.0);
        let mut item = Item {
            id: 1,
            name: "a".into(),
            kind: Kind::Shape(s),
        };
        item.set_bounds(Rect::new(100.0, 100.0, 20.0, 40.0));
        assert_eq!(item.bounds(), Rect::new(100.0, 100.0, 20.0, 40.0));
        assert_eq!(at(item.shape().unwrap().segment(0), 0.5), [110.0, 100.0]);
    }
}
