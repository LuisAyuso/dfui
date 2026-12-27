//! What is being drawn: layers of shapes and components on an artboard of
//! fixed size, saved as JSON.

use std::path::{Path as FilePath, PathBuf};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<Reference>,
    /// Bottom first, as they paint.
    pub layers: Vec<Layer>,
}

/// An image to draw after, shown under the layers and never exported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    /// In the file relative to it, if the image lies beside or below it.
    pub path: PathBuf,
    pub frame: Frame,
    /// 0..=100.
    pub percent: u8,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Caption>,
}

/// Text that runs along an outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Caption {
    pub text: String,
    pub size: f32,
    pub bold: bool,
    pub align: Align,
    pub color: Paint,
    /// Px further along the outline, and off it.
    pub shift: f32,
    pub lift: f32,
    /// Runs the other way, and so on the outline's other side.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip: bool,
    /// The app sets the text; a field of the exported struct.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bound: bool,
}

impl Caption {
    pub fn new(color: Paint) -> Caption {
        Caption {
            text: "Text".into(),
            size: 16.0,
            bold: false,
            align: Align::Center,
            color,
            shift: 0.0,
            lift: 6.0,
            flip: false,
            bound: false,
        }
    }
}

impl Align {
    /// The share of the spare room before the text.
    pub fn share(self) -> f32 {
        match self {
            Align::Start => 0.0,
            Align::Center => 0.5,
            Align::End => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub at: Point,
    /// Control point of the segment that leaves this node; straight without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<Point>,
    /// Radius that rounds the corner here; sharp at 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub round: f32,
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

fn is_zero(v: &f32) -> bool {
    *v == 0.0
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

/// The piece of a quadratic from `t0` to `t1`.
fn part(q: Quad, t0: f32, t1: f32) -> Quad {
    let [a, c, b] = q;
    let middle = lerp(lerp(a, c, t0), lerp(c, b, t0), t1);
    [at(q, t0), middle, at(q, t1)]
}

fn length(q: Quad) -> f32 {
    let points = dfui::path::flatten(&[q]);
    points.windows(2).map(|w| distance(w[0], w[1])).sum()
}

/// Where on `q` lies `d` px along it from its start, or its end.
fn along(q: Quad, d: f32, from_end: bool) -> f32 {
    const STEPS: usize = 64;
    let place = |s: usize| {
        let t = s as f32 / STEPS as f32;
        if from_end { 1.0 - t } else { t }
    };
    let mut gone = 0.0;
    for s in 0..STEPS {
        let step = distance(at(q, place(s)), at(q, place(s + 1)));
        if gone + step >= d && step > 0.0 {
            return place(s) + (place(s + 1) - place(s)) * (d - gone) / step;
        }
        gone += step;
    }
    place(STEPS)
}

/// Direction from `a` to `b`, or to `c` where those are one point.
fn heading(a: Point, b: Point, c: Point) -> Option<Point> {
    let to = if distance(a, b) > 1e-4 { b } else { c };
    let len = distance(a, to);
    (len > 1e-4).then_some([(to[0] - a[0]) / len, (to[1] - a[1]) / len])
}

/// How far the line turns from `a` into `b`, in radians; `None` where it all
/// but goes straight on or straight back.
fn turn(a: Quad, b: Quad) -> Option<f32> {
    let back = heading(a[2], a[1], a[0])?;
    let on = heading(b[0], b[1], b[2])?;
    let turn = (-(back[0] * on[0] + back[1] * on[1]))
        .clamp(-1.0, 1.0)
        .acos();
    (0.02..std::f32::consts::PI - 0.02)
        .contains(&turn)
        .then_some(turn)
}

/// The curve from the end of `a` to the start of `b`, touching both; a
/// circle's between straight sides.
fn arc(a: Quad, b: Quad, turn: f32) -> Vec<Quad> {
    let (from, to) = (a[2], b[0]);
    let straight = |q: Quad| {
        let [a, c, b] = q;
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() < 1e-2
    };
    // `a` and `b` can be cut down to nothing, but keep their direction.
    let (Some(out), Some(back)) = (heading(from, a[1], a[0]), heading(to, b[1], b[2])) else {
        return vec![[from, lerp(from, to, 0.5), to]];
    };
    let (u, v) = (out.map(|k| -k), back.map(|k| -k));
    let cross = u[0] * v[1] - u[1] * v[0];
    // Where the two directions cross; between bent sides that may be behind.
    let d = [to[0] - from[0], to[1] - from[1]];
    let (s, t) = (
        (d[0] * v[1] - d[1] * v[0]) / cross,
        (d[0] * u[1] - d[1] * u[0]) / cross,
    );
    if cross.abs() < 1e-4 || s <= 0.0 || t <= 0.0 {
        return vec![[from, lerp(from, to, 0.5), to]];
    }
    let corner = [from[0] + u[0] * s, from[1] + u[1] * s];
    if !straight(a) || !straight(b) {
        return vec![[from, corner, to]];
    }
    let radius = s / (turn / 2.0).tan();
    // `v` points back at the corner, so the line turns the other way.
    let side = -cross.signum();
    // The center is square to `u`, towards the turn's inside.
    let center = [
        from[0] - u[1] * radius * side,
        from[1] + u[0] * radius * side,
    ];
    let n = (turn / std::f32::consts::FRAC_PI_4).ceil().max(1.0) as usize;
    let start = [from[0] - center[0], from[1] - center[1]];
    let point = |angle: f32, k: f32| {
        let (sin, cos) = (angle * side).sin_cos();
        [
            center[0] + k * (start[0] * cos - start[1] * sin),
            center[1] + k * (start[0] * sin + start[1] * cos),
        ]
    };
    let step = turn / n as f32;
    let reach = 1.0 / (step / 2.0).cos();
    (0..n)
        .map(|i| {
            let i = i as f32;
            [
                point(i * step, 1.0),
                point((i + 0.5) * step, reach),
                point((i + 1.0) * step, 1.0),
            ]
        })
        .collect()
}

impl Node {
    pub fn new(x: f32, y: f32) -> Node {
        Node {
            at: [x, y],
            bend: None,
            round: 0.0,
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

    /// The sides from node to node, with sharp corners.
    pub fn quads(&self) -> Vec<Quad> {
        (0..self.segments()).map(|i| self.segment(i)).collect()
    }

    /// Whether two sides meet at node `i`: an open line's ends have one.
    pub fn is_corner(&self, i: usize) -> bool {
        self.segments() > 1 && (self.closed || (i > 0 && i + 1 < self.nodes.len()))
    }

    /// The sides as they are drawn, with the corners rounded.
    pub fn drawn(&self) -> Vec<Quad> {
        let (sides, n) = (self.quads(), self.nodes.len());
        let rounds = |i: usize| self.nodes[i].round > 0.0 && self.is_corner(i);
        if !(0..n).any(rounds) {
            return sides;
        }
        // The part of each side left between its rounded ends, and the arc
        // at each side's end.
        let mut keep = vec![(0.0, 1.0); sides.len()];
        let mut arcs: Vec<Vec<Quad>> = vec![Vec::new(); sides.len()];
        for i in (0..n).filter(|i| rounds(*i)) {
            let prev = (i + n - 1) % n;
            let Some(turn) = turn(sides[prev], sides[i]) else {
                continue;
            };
            // A side with two rounded ends gives each at most half.
            let room = |side: usize, other: usize| {
                length(sides[side]) * if rounds(other) { 0.5 } else { 1.0 }
            };
            let room = room(prev, prev).min(room(i, (i + 1) % n));
            let cut = (self.nodes[i].round * (turn / 2.0).tan()).min(room);
            let (from, to) = (along(sides[prev], cut, true), along(sides[i], cut, false));
            keep[prev].1 = from;
            keep[i].0 = to;
            arcs[prev] = arc(part(sides[prev], 0.0, from), part(sides[i], to, 1.0), turn);
        }
        let mut out: Vec<Quad> = Vec::new();
        for ((side, (from, to)), arc) in sides.iter().zip(keep).zip(arcs) {
            if to - from > 1e-3 {
                out.push(part(*side, from, to));
            }
            out.extend(arc);
        }
        // Each starts exactly where the last ended, so no gap opens.
        for i in 1..out.len() {
            out[i][0] = out[i - 1][2];
        }
        if self.closed
            && let Some(end) = out.last().map(|q| q[2])
        {
            out[0][0] = end;
        }
        out
    }

    /// The area enclosed, an open line's too, from its end back to its start.
    pub fn area(&self) -> Path {
        let mut quads = self.drawn();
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
            round: 0.0,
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

fn folder(path: &FilePath) -> Option<PathBuf> {
    Some(std::path::absolute(path).ok()?.parent()?.to_owned())
}

impl Document {
    pub fn new() -> Document {
        Document {
            name: "Untitled".into(),
            width: 360.0,
            height: 480.0,
            background: Some(Paint::role(Role::Surface)),
            reference: None,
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

    pub fn read(path: &FilePath) -> Result<Document, String> {
        let s = std::fs::read_to_string(path).map_err(|e| e.to_string());
        let doc = s.and_then(|s| Document::from_json(&s));
        let mut doc = doc.map_err(|e| format!("{}: {e}", path.display()))?;
        if let (Some(r), Some(dir)) = (&mut doc.reference, folder(path)) {
            r.path = dir.join(&r.path);
        }
        Ok(doc)
    }

    /// The file's text for `path`, which [`read`](Self::read) takes back.
    pub fn written(&self, path: &FilePath) -> String {
        let mut doc = self.clone();
        if let (Some(r), Some(dir)) = (&mut doc.reference, folder(path))
            && let Ok(near) = r.path.strip_prefix(dir)
        {
            r.path = near.to_owned();
        }
        doc.to_json()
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
            text: None,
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
    fn rounded_corners_are_circles_that_join_the_sides() {
        let mut s = square();
        s.nodes[1].round = 4.0;
        let q = s.drawn();
        assert_eq!(q.len(), 4 + 2, "a quarter circle takes two curves");
        let center = [6.0, 4.0];
        let on = q
            .iter()
            .filter(|q| (distance(at(**q, 0.5), center) - 4.0).abs() < 0.02);
        assert_eq!(on.count(), 2);
        s.nodes.iter_mut().for_each(|n| n.round = 99.0);
        for q in s.drawn() {
            let d = distance(at(q, 0.5), [5.0, 5.0]);
            assert!((d - 5.0).abs() < 0.02, "no larger than fits: {d}");
        }
        let q = s.drawn();
        assert!(q.windows(2).all(|w| w[0][2] == w[1][0]) && q[0][0] == q[q.len() - 1][2]);
        assert_eq!(s.bounds(), Rect::new(0.0, 0.0, 10.0, 10.0));
        // The other way around, and an open line's ends.
        s.nodes.reverse();
        s.closed = false;
        let q = s.drawn();
        assert_eq!((q[0][0], q[q.len() - 1][2]), ([0.0, 10.0], [0.0, 0.0]));
        assert!(s.encloses([5.0, 5.0]) && !s.encloses([9.8, 9.8]));
    }

    #[test]
    fn a_corner_between_bent_sides_is_rounded_without_a_kink() {
        let mut s = square();
        s.bend(0, [5.0, -3.0], 0.0);
        s.nodes[1].round = 2.0;
        let q = s.drawn();
        assert_eq!(q.len(), 5);
        for (a, b) in [(q[0], q[1]), (q[1], q[2])] {
            assert!(turn(a, b).is_none(), "{a:?} runs on into {b:?}");
        }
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
