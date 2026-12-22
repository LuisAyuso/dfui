use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::anim::Lerp;

/// An sRGB color with straight alpha, each channel in 0..=1. Blending
/// happens in sRGB, as in browsers.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Color {
    /// Red.
    pub r: f32,
    /// Green.
    pub g: f32,
    /// Blue.
    pub b: f32,
    /// Opacity: 0 transparent, 1 opaque.
    pub a: f32,
}

impl Color {
    /// Draws nothing.
    pub const TRANSPARENT: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    /// Opaque white.
    pub const WHITE: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    /// Opaque black.
    pub const BLACK: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    /// sRGB `0xRRGGBB`.
    pub const fn hex(rgb: u32) -> Color {
        Color {
            r: ((rgb >> 16) & 0xff) as f32 / 255.0,
            g: ((rgb >> 8) & 0xff) as f32 / 255.0,
            b: (rgb & 0xff) as f32 / 255.0,
            a: 1.0,
        }
    }

    /// The same color at opacity `a`, replacing the current one.
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }

    /// `self` at `t` 0, `to` at `t` 1, blended per channel, alpha included.
    pub fn mix(self, to: Color, t: f32) -> Color {
        self.lerp(to, t)
    }

    /// Moves `t` of the way to white, keeping alpha.
    pub fn lighten(self, t: f32) -> Color {
        self.mix(Color::WHITE.alpha(self.a), t)
    }

    /// Moves `t` of the way to black, keeping alpha.
    pub fn darken(self, t: f32) -> Color {
        self.mix(Color::BLACK.alpha(self.a), t)
    }

    /// WCAG contrast ratio between two opaque colors, 1 (none) to 21.
    pub fn contrast(self, other: Color) -> f32 {
        let lin = |v: f32| match v <= 0.04045 {
            true => v / 12.92,
            false => ((v + 0.055) / 1.055).powf(2.4),
        };
        let l = |c: Color| 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
        let (a, b) = (l(self), l(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Whichever of `a` and `b` contrasts more with `self`, e.g. dark or
    /// white text on a badge of any color.
    pub fn readable(self, a: Color, b: Color) -> Color {
        match self.contrast(a) >= self.contrast(b) {
            true => a,
            false => b,
        }
    }

    pub(super) fn rgba(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// An axis-aligned box in logical px, y growing downward.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// A box with its top-left corner at `x`, `y`.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    /// Whether the point is inside: left and top edges count, right and bottom don't.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    /// The overlap of both boxes; zero-sized where they don't meet.
    pub fn intersect(&self, o: &Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = (self.x + self.w).min(o.x + o.w);
        let b = (self.y + self.h).min(o.y + o.h);
        Rect::new(x, y, (r - x).max(0.0), (b - y).max(0.0))
    }

    /// Whether both boxes share some area; touching edges don't count.
    pub fn overlaps(&self, o: &Rect) -> bool {
        let i = self.intersect(o);
        i.w > 0.0 && i.h > 0.0
    }

    /// The smallest box containing both.
    pub fn union(&self, o: &Rect) -> Rect {
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        let r = (self.x + self.w).max(o.x + o.w);
        let b = (self.y + self.h).max(o.y + o.h);
        Rect::new(x, y, r - x, b - y)
    }
}

/// Places labels or markers without overlaps: each takes the first of its
/// candidate spots that's still free, in the order they're placed, so place
/// the most important first. E.g. map labels right of their point or else
/// left, dropped when neither fits, so more show as zooming in makes room.
// ponytail: O(placed) per spot, fine for hundreds; a grid for thousands.
#[derive(Clone, Debug, Default)]
pub struct Placer {
    taken: Vec<Rect>,
}

impl Placer {
    pub fn new() -> Self {
        Self::default()
    }

    /// The first of `spots` that overlaps nothing placed yet, now taken;
    /// `None` leaves everything as it was.
    pub fn place(&mut self, spots: impl IntoIterator<Item = Rect>) -> Option<Rect> {
        let at = spots.into_iter().find(|s| self.is_free(s))?;
        self.taken.push(at);
        Some(at)
    }

    /// Whether `r` overlaps nothing placed, without taking it; e.g. to skip a
    /// dot that a placed label would cover.
    pub fn is_free(&self, r: &Rect) -> bool {
        !self.taken.iter().any(|t| t.overlaps(r))
    }
}

/// A rendered frame: sRGB RGBA8, row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Four bytes per pixel, `width * height` pixels.
    pub rgba: Vec<u8>,
}

/// The radius of each corner of a box, logical px. One number rounds all four
/// alike: `Radius::all(8.0)`, or `8.0` where a widget takes a radius. Drawn
/// at most half the box's shorter side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Radius {
    /// Top left.
    pub top_left: f32,
    /// Top right.
    pub top_right: f32,
    /// Bottom right.
    pub bottom_right: f32,
    /// Bottom left.
    pub bottom_left: f32,
}

impl Radius {
    /// The same radius at every corner.
    pub const fn all(r: f32) -> Radius {
        Radius::new(r, r, r, r)
    }

    /// Clockwise from the top left, as in CSS.
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Radius {
        Radius {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    /// Only the top corners round, e.g. a sheet on the bottom edge.
    pub const fn top(r: f32) -> Radius {
        Radius::new(r, r, 0.0, 0.0)
    }

    /// Only the bottom corners round.
    pub const fn bottom(r: f32) -> Radius {
        Radius::new(0.0, 0.0, r, r)
    }

    /// The corners of a box `by` px inside this one, so the two curves run
    /// parallel; negative for one outside.
    pub fn inset(self, by: f32) -> Radius {
        self.array().map(|r| (r - by).max(0.0)).into()
    }

    pub(crate) fn array(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }
}

impl From<f32> for Radius {
    fn from(r: f32) -> Self {
        Radius::all(r)
    }
}

impl From<[f32; 4]> for Radius {
    fn from([a, b, c, d]: [f32; 4]) -> Self {
        Radius::new(a, b, c, d)
    }
}

#[cfg(test)]
impl Pixels {
    pub(super) fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        self.rgba[i..i + 4].try_into().unwrap()
    }
}

/// Immutable RGBA8 pixels, cheap to clone and safe to build on any thread.
/// Decoding is up to the app. The pixels leave RAM once uploaded, and the GPU
/// copy lives until the last clone drops.
#[derive(Clone)]
pub struct Bitmap(pub(super) Arc<BitmapData>);

pub(super) struct BitmapData {
    pub(super) id: u32,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) store: Mutex<Store>,
}

pub(super) enum Store {
    /// Premultiplied sRGB, not uploaded yet.
    Ram(Box<[u8]>),
    Gpu(Uploaded),
}

/// `device` is `None` for an app's texture, which is on the shared device.
/// Wrapped so the compiler doesn't re-derive `Send`/`Sync` through wgpu's
/// internals, which overflows its recursion limit in every crate that checks a
/// `Bitmap`.
pub(super) struct Uploaded {
    pub(super) view: wgpu::TextureView,
    pub(super) device: Option<wgpu::Device>,
}

// SAFETY: wgpu's handles are Send + Sync except on wasm with atomics.
#[cfg(not(all(target_arch = "wasm32", target_feature = "atomics")))]
unsafe impl Send for Uploaded {}
#[cfg(not(all(target_arch = "wasm32", target_feature = "atomics")))]
unsafe impl Sync for Uploaded {}

static NEXT_BITMAP: AtomicU32 = AtomicU32::new(1);

impl Bitmap {
    /// Straight-alpha sRGB RGBA8, row-major, as image decoders produce it.
    /// Larger than the GPU's texture limit, it is drawn downscaled.
    pub fn from_rgba8(width: u32, height: u32, mut rgba: Vec<u8>) -> Bitmap {
        assert_eq!(
            rgba.len() as u64,
            width as u64 * height as u64 * 4,
            "rgba size"
        );
        for p in rgba.as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
        Bitmap::new(width, height, Store::Ram(rgba.into()))
    }

    /// Draws `texture`, which the app keeps drawing into: an `Rgba8Unorm` or
    /// `Rgba16Float` texture with `TEXTURE_BINDING` usage on
    /// [`gpu()`](crate::gpu)'s device, holding premultiplied sRGB. In
    /// `Rgba16Float`, values above 1.0 are brighter than SDR white and show so
    /// when [`hdr()`](crate::hdr) is on, and values below 0 are colors outside
    /// sRGB's gamut. Each call is a new bitmap, so a frame that shows new
    /// contents needs a new one.
    pub fn from_texture(texture: &wgpu::Texture) -> Bitmap {
        assert!(
            matches!(
                texture.format(),
                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba16Float
            ),
            "texture format {:?}",
            texture.format()
        );
        let view = texture.create_view(&Default::default());
        let store = Store::Gpu(Uploaded { view, device: None });
        Bitmap::new(texture.width(), texture.height(), store)
    }

    fn new(width: u32, height: u32, store: Store) -> Bitmap {
        Bitmap(Arc::new(BitmapData {
            id: NEXT_BITMAP.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            store: Mutex::new(store),
        }))
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.0.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.0.height
    }
}

/// How a bitmap fills a box whose shape differs from its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Stretched over the whole box, aspect ratio ignored.
    #[default]
    Fill,
    /// Whole and as large as fits; the rest of the box stays empty.
    Contain,
    /// Covers the whole box; what sticks out is cut off.
    Cover,
    /// As wide as the box: cut off if taller, empty space if shorter.
    Width,
    /// As tall as the box: cut off if wider, empty space if narrower.
    Height,
}

impl Fit {
    /// Where `src`, a part of a bitmap in its pixels, lands in `area`: scaled,
    /// placed by `anchor` (0 is left or top, 1 right or bottom) and cut to
    /// `area`. Returns the box drawn into and the part of `src` it shows.
    pub fn place(self, area: Rect, src: Rect, anchor: (f32, f32)) -> (Rect, Rect) {
        let (sx, sy) = (area.w / src.w.max(1e-6), area.h / src.h.max(1e-6));
        let (kx, ky) = match self {
            Fit::Fill => (sx, sy),
            Fit::Contain => (sx.min(sy), sx.min(sy)),
            Fit::Cover => (sx.max(sy), sx.max(sy)),
            Fit::Width => (sx, sx),
            Fit::Height => (sy, sy),
        };
        let (kx, ky) = (kx.max(1e-6), ky.max(1e-6));
        let (w, h) = (src.w * kx, src.h * ky);
        let placed = Rect::new(
            area.x + (area.w - w) * anchor.0,
            area.y + (area.h - h) * anchor.1,
            w,
            h,
        );
        let dest = placed.intersect(&area);
        let part = Rect::new(
            src.x + (dest.x - placed.x) / kx,
            src.y + (dest.y - placed.y) / ky,
            dest.w / kx,
            dest.h / ky,
        );
        (dest, part)
    }
}

/// How a scaled bitmap's pixels are sampled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    /// Smooth: blends neighboring pixels.
    #[default]
    Linear,
    /// Sharp square pixels, for pixel art, QR codes or a zoomed-in photo.
    Nearest,
}

/// A soft shadow: the shape's box moved by `offset`, its edge faded over `blur`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    /// Color at the shadow's darkest, inside the box.
    pub color: Color,
    /// Shift from the shape, logical px; positive is right and down.
    pub offset: (f32, f32),
    /// Logical px over which the edge fades, on each side of it.
    pub blur: f32,
}

#[cfg(test)]
mod tests {
    use super::{Bitmap, Color, Placer, Rect};

    #[test]
    fn readable_picks_the_higher_contrast() {
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 0.01);
        let ink = Color::hex(0x1d2030);
        assert_eq!(
            Color::hex(0x004572).readable(ink, Color::WHITE),
            Color::WHITE
        );
        assert_eq!(Color::hex(0x7fc700).readable(ink, Color::WHITE), ink);
    }

    #[test]
    fn placer_takes_the_first_free_spot() {
        let mut p = Placer::new();
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(p.place([a]), Some(a));
        // Right of the first is free; overlapping it isn't.
        let (over, beside) = (
            Rect::new(5.0, 0.0, 10.0, 10.0),
            Rect::new(10.0, 0.0, 10.0, 10.0),
        );
        assert_eq!(p.place([over, beside]), Some(beside));
        assert_eq!(p.place([over]), None);
        assert!(!p.is_free(&over) && p.is_free(&Rect::new(0.0, 10.0, 5.0, 5.0)));
    }

    #[test]
    #[should_panic(expected = "rgba size")]
    fn bitmap_size_check_does_not_overflow() {
        Bitmap::from_rgba8(65536, 65536, Vec::new());
    }
}
