//! Filled outlines drawn the same way as glyphs.

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::render::Rect;

/// `[x, y]` in logical px, y down.
pub type Point = [f32; 2];
/// Quadratic Bézier segment: start, control, end.
pub type Quad = [Point; 3];

/// Closed contours of quadratic segments in logical px (y down), filled by
/// nonzero winding like a glyph. Get one from `PaintCx::glyph_path` or
/// [`Path::polygon`]; draw it with `PaintCx::path`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    /// Each contour's segments in order, each starting where the last ended.
    pub contours: Vec<Vec<Quad>>,
}

impl Path {
    /// A single contour of straight edges through `points`.
    pub fn polygon(points: &[Point]) -> Path {
        let edges = (0..points.len())
            .map(|i| line(points[i], points[(i + 1) % points.len()]))
            .collect();
        Path {
            contours: vec![edges],
        }
    }

    /// The path moved by `dx`, `dy` logical px.
    pub fn offset(mut self, dx: f32, dy: f32) -> Path {
        for q in self.contours.iter_mut().flatten() {
            for p in q {
                *p = [p[0] + dx, p[1] + dy];
            }
        }
        self
    }
}

/// How [`stroke`] draws a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Logical px across.
    pub width: f32,
    /// Half-disk caps at the first and last point; ends are square without.
    pub caps: [bool; 2],
    /// Fill the outside of each bend; without, bends show a notch.
    pub bevels: bool,
}

impl Stroke {
    /// Square ends, bevelled bends.
    pub fn new(width: f32) -> Stroke {
        Stroke {
            width,
            caps: [false; 2],
            bevels: true,
        }
    }

    /// Round ends, bevelled bends.
    pub fn round(width: f32) -> Stroke {
        Stroke {
            caps: [true; 2],
            ..Stroke::new(width)
        }
    }
}

/// Segments in a round cap's half circle.
pub const CAP_STEPS: usize = 8;

/// The line through `points` as polygons: a rectangle per segment, a
/// triangle on the outside of each bend and half-disk caps, all wound the
/// same way so overlaps fill as one. Polygons rather than a [`Path`] for
/// callers that cut them first (a map tile); [`Path::stroke`] draws them.
pub fn stroke(points: &[Point], s: Stroke) -> Vec<Vec<Point>> {
    let h = s.width / 2.0;
    let normal = |a: Point, b: Point| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        (len > 0.0).then_some([-dy / len * h, dx / len * h])
    };
    let add = |p: Point, n: Point, k: f32| [p[0] + n[0] * k, p[1] + n[1] * k];
    let mut out = Vec::new();
    let n = points.len();
    if n < 2 {
        return out;
    }
    let ends = [(points[0], points[1]), (points[n - 1], points[n - 2])];
    for ((a, b), _) in ends.into_iter().zip(s.caps).filter(|(_, c)| *c) {
        let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
        let len = dx.hypot(dy);
        if len == 0.0 {
            continue;
        }
        let (ux, uy) = (dx / len * h, dy / len * h);
        let cap = (0..=CAP_STEPS).map(|i| {
            let t = std::f32::consts::PI * (i as f32 / CAP_STEPS as f32 - 0.5);
            let (sin, cos) = t.sin_cos();
            [a[0] + ux * cos - uy * sin, a[1] + uy * cos + ux * sin]
        });
        out.extend(clockwise(cap.collect()));
    }
    let mut last: Option<Point> = None;
    for w in points.windows(2) {
        let Some(m) = normal(w[0], w[1]) else {
            continue;
        };
        let quad = vec![
            add(w[0], m, 1.0),
            add(w[1], m, 1.0),
            add(w[1], m, -1.0),
            add(w[0], m, -1.0),
        ];
        out.extend(clockwise(quad));
        // Only the outside of a bend has a notch; the inside is covered.
        if let Some(l) = last.filter(|_| s.bevels) {
            let turn = l[0] * m[1] - l[1] * m[0];
            if turn != 0.0 {
                let k = -turn.signum();
                out.extend(clockwise(vec![w[0], add(w[0], l, k), add(w[0], m, k)]));
            }
        }
        last = Some(m);
    }
    out
}

/// `ring` wound clockwise on screen, or `None` if it encloses nothing.
fn clockwise(mut ring: Vec<Point>) -> Option<Vec<Point>> {
    let n = ring.len();
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    if n < 3 || area == 0.0 {
        return None;
    }
    if area < 0.0 {
        ring.reverse();
    }
    Some(ring)
}

impl Path {
    /// The line through `points`, ready for `PaintCx::path`; see [`stroke`].
    pub fn stroke(points: &[Point], s: Stroke) -> Path {
        Path {
            contours: stroke(points, s)
                .iter()
                .flat_map(|r| Path::polygon(r).contours)
                .collect(),
        }
    }
}

/// How far a [`flatten`]ed curve may stray from the true one, logical px.
const FLAT: f32 = 0.05;
/// Dashes one line is cut into at most, so a tiny pattern can't run away.
const MAX_DASHES: f32 = 10_000.0;
/// Shortest dash drawn: with round caps, a dot.
const DOT: f32 = 0.01;

/// The points of a line along `quads`, each starting where the last ended,
/// for [`stroke`] and [`dash`].
pub fn flatten(quads: &[Quad]) -> Vec<Point> {
    let mut out: Vec<Point> = quads.first().map(|q| q[0]).into_iter().collect();
    for &[a, c, b] in quads {
        // A chord over 1/n of a quadratic is off by |a - 2c + b| / 4n².
        let off = (a[0] - 2.0 * c[0] + b[0]).hypot(a[1] - 2.0 * c[1] + b[1]);
        let n = (off / (4.0 * FLAT)).sqrt().ceil().clamp(1.0, 100.0) as usize;
        out.extend((1..n).map(|i| {
            let t = i as f32 / n as f32;
            let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
            [0, 1].map(|k| u * a[k] + v * c[k] + w * b[k])
        }));
        out.push(b);
    }
    out
}

/// The line through `points` cut into dashes: `pattern` is the lengths of
/// dash and gap in turn, logical px, as in SVG. A dash of 0 is a dot under
/// [`Stroke::round`]. Around a line that ends where it starts the pattern is
/// stretched to fit a whole number of times, so no seam shows.
pub fn dash(points: &[Point], pattern: &[f32]) -> Vec<Vec<Point>> {
    let lengths = points.windows(2).map(|w| distance(w[0], w[1]));
    let total: f32 = lengths.sum();
    // An odd pattern runs twice, so dash and gap alternate.
    let turns = 1 + pattern.len() % 2;
    let mut pattern = pattern.repeat(turns);
    let period: f32 = pattern.iter().sum();
    let valid = pattern.iter().all(|&l| l >= 0.0) && period > 0.0 && period.is_finite();
    if !valid || total <= 0.0 || total / period > MAX_DASHES {
        return vec![points.to_vec()];
    }
    if points.first() == points.last() {
        let fit = total / period / (total / period).round().max(1.0);
        pattern.iter_mut().for_each(|l| *l *= fit);
    }
    let mut out = Vec::new();
    let (mut start, mut i) = (0.0, 0);
    let open = points.first() != points.last();
    while start <= total + DOT {
        let len = pattern[i % pattern.len()];
        if start >= total - DOT {
            // Nothing is left for a dash, but a dot may sit right on the end.
            if i % 2 == 0 && len == 0.0 && open {
                out.push(between(points, total - DOT, total));
            }
            break;
        }
        if i % 2 == 0 {
            out.push(between(points, start, (start + len.max(DOT)).min(total)));
        }
        start += len;
        i += 1;
    }
    out
}

fn distance(a: Point, b: Point) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Length of the line through `points`, logical px.
pub fn length(points: &[Point]) -> f32 {
    points.windows(2).map(|w| distance(w[0], w[1])).sum()
}

/// A line to place things along by their distance from its start.
pub(crate) struct Track<'a> {
    points: &'a [Point],
    /// Distance of each point from the first.
    along: Vec<f32>,
    /// Ends where it starts, so distances go around.
    closed: bool,
}

impl<'a> Track<'a> {
    /// `None` for a line without length.
    pub(crate) fn new(points: &'a [Point]) -> Option<Self> {
        let mut along = vec![0.0];
        for w in points.windows(2) {
            along.push(along[along.len() - 1] + distance(w[0], w[1]));
        }
        let total = along[along.len() - 1];
        let closed = points.len() > 2 && points.first() == points.last();
        (total > 0.0 && total.is_finite()).then_some(Track {
            points,
            along,
            closed,
        })
    }

    fn at(&self, d: f32) -> Point {
        let total = self.along[self.along.len() - 1];
        let d = match self.closed {
            true => d.rem_euclid(total),
            false => d.clamp(0.0, total),
        };
        let i = self.along.partition_point(|&a| a <= d);
        let i = i.clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let len = self.along[i] - self.along[i - 1];
        let t = if len > 0.0 {
            (d - self.along[i - 1]) / len
        } else {
            0.0
        };
        [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)
    }

    /// The point at `d` and the unit direction of the stretch `width` wide
    /// around it, or `None` past an end.
    pub(crate) fn place(&self, d: f32, width: f32) -> Option<(Point, Point)> {
        let total = self.along[self.along.len() - 1];
        if !self.closed && !(0.0..=total).contains(&d) {
            return None;
        }
        // Over the whole letter, or it would twitch at each corner of a
        // flattened curve.
        let h = (width / 2.0).max(0.5).min(total / 4.0);
        let (a, b) = (self.at(d - h), self.at(d + h));
        let len = distance(a, b);
        (len > 0.0).then(|| (self.at(d), [(b[0] - a[0]) / len, (b[1] - a[1]) / len]))
    }
}

/// The part of the line through `points` from `from` to `to` px along it.
fn between(points: &[Point], from: f32, to: f32) -> Vec<Point> {
    let (mut out, mut at) = (Vec::new(), 0.0);
    for w in points.windows(2) {
        let len = distance(w[0], w[1]);
        let (a, b) = (at, at + len);
        at = b;
        if len <= 0.0 || b <= from {
            continue;
        }
        let on = |d: f32| [0, 1].map(|k| w[0][k] + (w[1][k] - w[0][k]) * ((d - a) / len));
        if out.is_empty() {
            out.push(on(from.max(a)));
        }
        out.push(on(to.min(b)));
        if b >= to {
            break;
        }
    }
    out
}

impl Path {
    /// The line along `quads`, each starting where the last ended, dashed by
    /// `pattern` as [`dash`] takes it, or solid with an empty one. A line that
    /// ends where it starts is joined there.
    pub fn outline(quads: &[Quad], s: Stroke, pattern: &[f32]) -> Path {
        let mut points = flatten(quads);
        if !pattern.is_empty() {
            let dashes = dash(&points, pattern);
            let contours = dashes.iter().flat_map(|d| Path::stroke(d, s).contours);
            return Path {
                contours: contours.collect(),
            };
        }
        // Started halfway along an edge, the ends meet flush and every
        // corner is a bend.
        if points.len() > 2 && points.first() == points.last() {
            let (a, b) = (points[0], points[1]);
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            points[0] = middle;
            points.push(middle);
        }
        Path::stroke(&points, s)
    }
}

/// A [`Path`] stored on the GPU once, like a glyph, and drawn into any rect
/// with `PaintCx::shape`: scaling it costs nothing. Use it for icons and
/// other shapes drawn every frame; cheap to clone. Equal shapes share their
/// storage, which is reused once a shape hasn't been drawn for a while.
#[derive(Clone)]
pub struct Shape(pub(crate) Rc<ShapeData>);

pub(crate) struct ShapeData {
    /// Hash of the path and view; equal shapes share their storage.
    pub key: u64,
    pub path: Path,
    pub view: Rect,
}

impl Shape {
    /// A shape written by the `svg2path` tool, usually `include_bytes!`d;
    /// `None` if `bytes` aren't one or are truncated.
    pub fn from_bytes(bytes: &[u8]) -> Option<Shape> {
        let body = bytes.strip_prefix(b"DFP1")?;
        let mut words = body
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&w| u32::from_le_bytes(w));
        // Counts are u32 words too; reading them as f32 bits keeps one closure.
        let mut f = || words.next().map(f32::from_bits);
        let view = Rect::new(f()?, f()?, f()?, f()?);
        let lengths: Vec<u32> = (0..f()?.to_bits())
            .map(|_| f().map(f32::to_bits))
            .collect::<Option<_>>()?;
        let mut contours = Vec::new();
        for n in lengths {
            let quads = (0..n)
                .map(|_| Some([[f()?, f()?], [f()?, f()?], [f()?, f()?]]))
                .collect::<Option<_>>()?;
            contours.push(quads);
        }
        Some(Shape::new(Path { contours }, view))
    }

    /// `path` with `view` as the box that `PaintCx::shape` maps onto its
    /// target rect, like an SVG `viewBox`.
    pub fn new(path: Path, view: Rect) -> Shape {
        let mut h = crate::idmap::IdHasher::default();
        let bits = [view.x, view.y, view.w, view.h];
        let quads = path.contours.iter().flatten().flatten().flatten();
        for v in bits.iter().chain(quads) {
            v.to_bits().hash(&mut h);
        }
        let key = h.finish();
        Shape(Rc::new(ShapeData { key, path, view }))
    }

    /// This shape turned `degrees` clockwise about its view's center, e.g. a
    /// wind arrow. What turns out past the view box isn't drawn, so content
    /// inside the view's inscribed circle is always kept.
    pub fn rotated(&self, degrees: f32) -> Shape {
        let v = self.0.view;
        let (c, (sin, cos)) = (
            [v.x + v.w / 2.0, v.y + v.h / 2.0],
            degrees.to_radians().sin_cos(),
        );
        let turn = |[x, y]: Point| {
            let (dx, dy) = (x - c[0], y - c[1]);
            [c[0] + dx * cos - dy * sin, c[1] + dx * sin + dy * cos]
        };
        let contours = self.0.path.contours.iter();
        let contours = contours.map(|q| q.iter().map(|q| q.map(turn)).collect());
        Shape::new(
            Path {
                contours: contours.collect(),
            },
            v,
        )
    }

    /// This shape seen in a mirror, left and right swapped within its view,
    /// e.g. an arrow that points the other way.
    pub fn mirrored(&self) -> Shape {
        let v = self.0.view;
        let flip = |[x, y]: Point| [2.0 * v.x + v.w - x, y];
        // Backward, so the outlines still wind the same way.
        let contours = (self.0.path.contours.iter())
            .map(|c| c.iter().rev().map(|&[a, b, c]| [flip(c), flip(b), flip(a)]))
            .map(Iterator::collect);
        Shape::new(
            Path {
                contours: contours.collect(),
            },
            v,
        )
    }

    /// The box mapped onto the target rect when drawn.
    pub fn view(&self) -> Rect {
        self.0.view
    }

    /// The outline, in the coordinates of `view`.
    pub fn path(&self) -> &Path {
        &self.0.path
    }
}

/// A straight segment as a quadratic.
pub(crate) fn line(a: Point, b: Point) -> Quad {
    [a, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], b]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(r: &[Point]) -> f32 {
        let n = r.len();
        (0..n)
            .map(|i| r[i][0] * r[(i + 1) % n][1] - r[(i + 1) % n][0] * r[i][1])
            .sum::<f32>()
            / 2.0
    }

    #[test]
    fn straight_line_is_one_rectangle() {
        let s = stroke(&[[0.0, 0.0], [10.0, 0.0]], Stroke::new(2.0));
        assert_eq!(s.len(), 1);
        assert_eq!(area(&s[0]), 20.0);
    }

    #[test]
    fn caps_and_bevels_add_pieces_wound_alike() {
        let bend = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        let square = stroke(&bend, Stroke::new(2.0));
        assert_eq!(square.len(), 3, "two segments and the bend's bevel");
        let round = stroke(&bend, Stroke::round(2.0));
        assert_eq!(round.len(), 5, "plus a cap at each end");
        assert!(round.iter().all(|r| area(r) > 0.0));
        let notched = Stroke {
            bevels: false,
            ..Stroke::new(2.0)
        };
        assert_eq!(stroke(&bend, notched).len(), 2);
    }

    #[test]
    fn repeated_points_and_single_points_draw_nothing_extra() {
        assert!(stroke(&[[1.0, 1.0]], Stroke::round(2.0)).is_empty());
        let s = stroke(&[[0.0, 0.0], [0.0, 0.0], [5.0, 0.0]], Stroke::new(2.0));
        assert_eq!(s.len(), 1);
        assert_eq!(
            Path::stroke(&[[0.0, 0.0], [5.0, 0.0]], Stroke::new(1.0))
                .contours
                .len(),
            1
        );
    }

    #[test]
    fn flattened_curves_stay_on_the_curve() {
        let q = [[0.0, 0.0], [50.0, 100.0], [100.0, 0.0]];
        let p = flatten(&[q]);
        assert!(p.len() > 10);
        for [x, y] in &p {
            let t = x / 100.0;
            assert!((y - 200.0 * t * (1.0 - t)).abs() < 1e-3);
        }
        let straight = line([0.0, 0.0], [9.0, 0.0]);
        assert_eq!(flatten(&[straight]), [[0.0, 0.0], [9.0, 0.0]]);
    }

    #[test]
    fn dashes_follow_bends_and_dots_have_a_length() {
        let bend = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        let d = dash(&bend, &[8.0, 4.0]);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0], [[0.0, 0.0], [8.0, 0.0]]);
        assert_eq!(d[1], [[10.0, 2.0], [10.0, 10.0]]);
        let across = dash(&bend, &[2.0, 6.0, 4.0, 1.0]);
        assert_eq!(across[1], [[8.0, 0.0], [10.0, 0.0], [10.0, 2.0]]);
        let dots = dash(&bend, &[0.0, 5.0]);
        assert_eq!(dots.len(), 5, "one on each end");
        assert_eq!(dots[4][1], [10.0, 10.0]);
        assert!(
            !Path::stroke(&dots[1], Stroke::round(2.0))
                .contours
                .is_empty()
        );
        assert_eq!(dash(&bend, &[0.0, 0.0]), [bend.to_vec()], "no pattern");
    }

    #[test]
    fn a_closed_line_fits_whole_dashes_and_joins_its_corners() {
        let p = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [0.0, 10.0],
            [0.0, 0.0],
        ];
        let gaps = dash(&p, &[7.0, 4.0]);
        assert_eq!(gaps.len(), 4);
        assert_eq!(dash(&p, &[0.0, 5.0]).len(), 8, "no dot twice");
        assert!(gaps.iter().all(|d| {
            let len: f32 = d.windows(2).map(|w| distance(w[0], w[1])).sum();
            (len - 7.0 * 40.0 / 44.0).abs() < 1e-3
        }));
        let edges: Vec<Quad> = p.windows(2).map(|w| line(w[0], w[1])).collect();
        let solid = Path::outline(&edges, Stroke::new(2.0), &[]);
        assert_eq!(
            solid.contours.len(),
            5 + 4,
            "four edges, one halved, and four bends"
        );
    }

    #[test]
    fn a_quarter_turn_moves_a_point_from_the_top_to_the_right() {
        let up = Shape::new(
            Path::polygon(&[[5.0, 0.0], [6.0, 2.0], [4.0, 2.0]]),
            Rect::new(0.0, 0.0, 10.0, 10.0),
        );
        let tip = up.rotated(90.0).path().contours[0][0][0];
        assert!(
            (tip[0] - 10.0).abs() < 1e-4 && (tip[1] - 5.0).abs() < 1e-4,
            "{tip:?}"
        );
        assert_ne!(up.rotated(90.0).0.key, up.0.key, "stored apart");
    }
}
