use crate::render::Radius;
use crate::theme::Rounding;
use taffy::{AvailableSpace, Size, Style};

use super::Styled;
use crate::render::{Bitmap, Color};
use crate::text::Text;
use crate::widget::{Element, PaintCx, Widget};

/// A bitmap built by [`image`]; see there.
pub struct Image {
    bitmap: Bitmap,
    radius: Rounding,
    tint: Color,
    hero: Option<u64>,
    style: Style,
}

/// `bitmap` stretched over the widget's box. Its natural size is one logical
/// pixel per bitmap pixel, and a box sized on one axis keeps the aspect ratio.
#[doc = example!("image")]
pub fn image(bitmap: Bitmap) -> Image {
    let aspect = bitmap.width() as f32 / bitmap.height().max(1) as f32;
    Image {
        bitmap,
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
        let (w, h) = (self.bitmap.width() as f32, self.bitmap.height() as f32);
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
        (self.bitmap.width() as u64) << 32 | self.bitmap.height() as u64
    }
    fn paint(&self, cx: &mut PaintCx) {
        let draw = |cx: &mut PaintCx, r| cx.image(r, &self.bitmap, self.radius, self.tint);
        match self.hero {
            Some(tag) => cx.hero(tag, cx.rect, |cx, f| draw(cx, f.rect)),
            None => draw(cx, cx.rect),
        }
    }
}
