use crate::render::Radius;
use crate::theme::Rounding;
use taffy::{AvailableSpace, Size, Style};

use super::Styled;
use crate::render::{Bitmap, Color, Filter, Fit, Rect};
use crate::text::Text;
use crate::widget::{Element, PaintCx, Widget};

/// A bitmap built by [`image`]; see there.
pub struct Image {
    bitmap: Bitmap,
    src: Rect,
    fit: Fit,
    anchor: (f32, f32),
    filter: Filter,
    radius: Rounding,
    tint: Color,
    hero: Option<u64>,
    style: Style,
}

/// `bitmap` stretched over the widget's box, or placed by [`Image::fit`]. Its
/// natural size is one logical pixel per bitmap pixel, and a box sized on one
/// axis keeps the aspect ratio.
#[doc = example!("image")]
pub fn image(bitmap: Bitmap) -> Image {
    let src = Rect::new(0.0, 0.0, bitmap.width() as f32, bitmap.height() as f32);
    let aspect = src.w / src.h.max(1.0);
    Image {
        bitmap,
        src,
        fit: Fit::Fill,
        anchor: (0.5, 0.5),
        filter: Filter::Linear,
        radius: Rounding::Fixed(Radius::all(0.0)),
        tint: Color::WHITE,
        hero: None,
        style: Style {
            aspect_ratio: Some(aspect),
            ..Style::default()
        },
    }
}

impl Image {
    /// How the picture fills a box of another shape: stretched (the default),
    /// letterboxed, cropped, or matching one side.
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }
    /// Where the picture sits in its box, as fractions of the free space: `(0.5,
    /// 0.5)` centers it (the default), `(0.0, 0.0)` is the top left. With
    /// [`Fit::Cover`] it picks which part stays visible.
    pub fn anchor(mut self, x: f32, y: f32) -> Self {
        self.anchor = (x, y);
        self
    }
    /// Shows only `src`, a part of the bitmap in its pixels, as if the bitmap
    /// were that part: a sprite from a sheet, or a crop. Sets the natural size
    /// and aspect ratio too.
    pub fn crop(mut self, src: Rect) -> Self {
        self.src = src;
        self.style.aspect_ratio = Some(src.w / src.h.max(1e-6));
        self
    }
    /// How pixels are sampled when scaled: [`Filter::Nearest`] keeps them sharp.
    pub fn filter(mut self, f: Filter) -> Self {
        self.filter = f;
        self
    }
    /// Rounds the image's corners, all alike or each its own.
    pub fn radius(mut self, r: impl Into<Rounding>) -> Self {
        self.radius = r.into();
        self
    }
    /// Multiplies every pixel; `Color::WHITE.alpha(a)` fades the image.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = c;
        self
    }
    /// Shares the picture with other widgets under `tag`: it flies here from
    /// the one that showed it before; see [`PaintCx::hero`].
    #[doc = example!("hero")]
    pub fn hero(mut self, tag: impl std::hash::Hash) -> Self {
        self.hero = Some(crate::idmap::hash(tag));
        self
    }
}

impl From<Image> for Element {
    fn from(w: Image) -> Self {
        Element::new(w)
    }
}

impl Styled for Image {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Image {
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn measure(
        &self,
        known: Size<Option<f32>>,
        _available: Size<AvailableSpace>,
        _text: &Text,
    ) -> Size<f32> {
        let (w, h) = (self.src.w, self.src.h);
        match (known.width, known.height) {
            (Some(kw), Some(kh)) => Size {
                width: kw,
                height: kh,
            },
            (Some(kw), None) => Size {
                width: kw,
                height: kw * h / w.max(1.0),
            },
            (None, Some(kh)) => Size {
                width: kh * w / h.max(1.0),
                height: kh,
            },
            (None, None) => Size {
                width: w,
                height: h,
            },
        }
    }
    fn measure_key(&self) -> u64 {
        (self.src.w.to_bits() as u64) << 32 | self.src.h.to_bits() as u64
    }
    fn paint(&self, cx: &mut PaintCx) {
        let draw = |cx: &mut PaintCx, r| {
            let (dest, src) = self.fit.place(r, self.src, self.anchor);
            cx.image_region(dest, &self.bitmap, src, self.radius, self.tint, self.filter);
        };
        match self.hero {
            Some(tag) => cx.hero(tag, cx.rect, |cx, f| draw(cx, f.rect)),
            None => draw(cx, cx.rect),
        }
    }
}
