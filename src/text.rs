use crate::idmap::IdMap;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use harfrust::{Buffer, ShapeOptions, ShapePlan, ShapePlanKey, ShaperFont};
use read_fonts::model::Font as Face;
use read_fonts::types::GlyphId;
use taffy::Direction;
use unicode_bidi::{Level, ParagraphBidiInfo};
use unicode_segmentation::UnicodeSegmentation;

use crate::outline::{Block, Outlines};
use crate::path::{Path, Point, Quad, Shape, Track};
use crate::render::{Color, Rect, Scene};
use crate::theme::{TextSize, TextSizes, TextStyle};

/// The part of a theme that text is measured with.
/// The last part: whether the interface reads right to left.
pub(crate) type Type = (Fonts, TextSizes, bool);

/// TrueType/OpenType font data. Fonts are told apart by address, so keep each
/// one in a `static`; it is parsed on first use, and data that doesn't parse
/// draws in the default font.
#[derive(Clone, Copy)]
pub struct Font(pub &'static [u8]);

// Names without font data of their own: [`Fonts`] says what they draw.
static ITALIC: [u8; 1] = *b"i";
static BOLD_ITALIC: [u8; 1] = *b"I";

// The bytes themselves are statics: only a reference to a static item has
// one address in every crate; a const's data is copied per crate using it.
static DEJAVU: [u8; include_bytes!("../assets/DejaVuSans.ttf").len()] =
    *include_bytes!("../assets/DejaVuSans.ttf");
static DEJAVU_BOLD: [u8; include_bytes!("../assets/DejaVuSans-Bold.ttf").len()] =
    *include_bytes!("../assets/DejaVuSans-Bold.ttf");

impl Font {
    /// The theme's regular font, bundled DejaVu Sans unless its [`Fonts`] say
    /// otherwise. DejaVu is also the fallback for chars a font lacks.
    pub const DEFAULT: Font = Font(&DEJAVU);
    /// The theme's bold font, bundled DejaVu Sans Bold by default.
    pub const BOLD: Font = Font(&DEJAVU_BOLD);
    /// The theme's italic; its regular font slanted by default.
    pub const ITALIC: Font = Font(&ITALIC);
    /// The theme's bold italic; its bold font slanted by default.
    pub const BOLD_ITALIC: Font = Font(&BOLD_ITALIC);

    /// The heavier one of the same style, for the fonts a theme names.
    pub(crate) fn bolder(self) -> Option<Font> {
        [
            (Font::DEFAULT, Font::BOLD),
            (Font::ITALIC, Font::BOLD_ITALIC),
        ]
        .into_iter()
        .find_map(|(f, b)| (f == self).then_some(b))
    }
}

impl PartialEq for Font {
    fn eq(&self, o: &Font) -> bool {
        std::ptr::eq(self.0.as_ptr(), o.0.as_ptr())
    }
}

impl Eq for Font {}

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Font({:p})", self.0.as_ptr())
    }
}

/// The typeface behind [`Font::DEFAULT`], [`Font::BOLD`] and the italics.
/// Set it in [`Theme::fonts`](crate::Theme::fonts), or `provide` one to give
/// a subtree its own and keep its colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fonts {
    /// [`Font::DEFAULT`].
    pub regular: Font,
    /// [`Font::BOLD`], best of the same family: pressed labels, tabs and
    /// `wait_text` morph between the two.
    pub bold: Font,
    /// [`Font::ITALIC`]; `None` slants `regular`.
    pub italic: Option<Font>,
    /// [`Font::BOLD_ITALIC`]; `None` slants `bold`.
    pub bold_italic: Option<Font>,
}

impl Fonts {
    /// A family without its own italics: they are slanted from these two.
    pub const fn new(regular: Font, bold: Font) -> Fonts {
        Fonts {
            regular,
            bold,
            italic: None,
            bold_italic: None,
        }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Fonts::new(Font::DEFAULT, Font::BOLD)
    }
}

/// Rightward lean of a slanted font per unit of height, about 11°.
const SLANT: f32 = 0.2;

/// A parsed font, upright or slanted.
struct Loaded {
    data: *const u8,
    slant: f32,
    face: Face,
}

impl Hash for Font {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.as_ptr().hash(h);
    }
}

impl Default for Font {
    fn default() -> Self {
        Font::DEFAULT
    }
}

#[derive(Clone, Copy)]
struct Glyph {
    /// Em-space quad corners, y up.
    em: [f32; 4],
    /// Quad relative to pen position on the baseline, in em, y down.
    plane: Rect,
    /// Band header offset, horizontal and vertical band counts.
    bands: [f32; 3],
}

struct StoredShape {
    /// `None` for a shape with nothing to fill.
    stored: Option<(Glyph, Block)>,
    drawn: u64,
}

/// Em-unit contours (y up) at `size` px, y down, pen moved to `at`.
fn scaled(contours: Vec<Vec<Quad>>, size: f32, at: Point) -> Path {
    let at = |[x, y]: Point| [at[0] + x * size, at[1] - y * size];
    Path {
        contours: (contours.into_iter())
            .map(|c| c.into_iter().map(|q| q.map(at)).collect())
            .collect(),
    }
}

/// Index into [`Text::faces`].
type FaceId = usize;

pub(crate) struct PositionedGlyph {
    face: FaceId,
    id: GlyphId,
    pub(crate) x: f32,
    /// Baseline plus the shaper's vertical offset, y down.
    pub(crate) y: f32,
}

pub struct TextLayout {
    pub(crate) glyphs: Vec<PositionedGlyph>,
    pub width: f32,
    pub height: f32,
}

/// Where [`Text::wrap`] put each word and line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wrapped {
    /// Each word in order; runs of spaces make no words.
    pub words: Vec<TextWord>,
    /// Each line in order: one per wrap and per `\n`.
    pub lines: Vec<TextLine>,
}

/// A word of a [`Wrapped`] layout.
#[derive(Clone, Debug, PartialEq)]
pub struct TextWord {
    /// Bytes of the laid-out string.
    pub range: std::ops::Range<usize>,
    /// Its box in the layout, logical px, top left at the origin: as wide as
    /// the word and as tall as its line.
    pub rect: Rect,
    /// Index of its line in [`Wrapped::lines`].
    pub line: usize,
}

/// A line of a [`Wrapped`] layout.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    /// Bytes of the laid-out string, without the space or newline it broke at.
    pub range: std::ops::Range<usize>,
    /// y of the baseline, logical px from the layout's top.
    pub baseline: f32,
    /// Width of its words and the spaces between them, logical px.
    pub width: f32,
}

/// A word shaped once at size 1; positions scale with the font size.
struct ShapedWord {
    text: String,
    glyphs: Vec<PositionedGlyph>,
    clusters: Vec<(usize, f32)>,
    advance: f32,
}

struct Cached {
    text: String,
    layout: Rc<TextLayout>,
    used: Cell<bool>,
}

/// Fonts plus lazily-built glyph outlines, rendered analytically on the GPU.
pub struct Text {
    /// Parsed fonts by first use; index 0 is bundled DejaVu Sans.
    faces: RefCell<Vec<Loaded>>,
    /// The fonts of the node being measured, painted or sent an event, and
    /// their faces: regular, bold, italic, bold italic.
    fonts: Cell<(Fonts, [FaceId; 4])>,
    /// The sizes of that node's theme.
    sizes: Cell<TextSizes>,
    /// Whether that node's interface reads right to left.
    rtl: Cell<bool>,
    /// Shape plans are costly to build; one per font, script and direction.
    plans: RefCell<Vec<(FaceId, Rc<ShapePlan>)>>,
    buffer: RefCell<Option<Buffer>>,
    /// Shaped words by hash of (face, word).
    // ponytail: cleared whole at WORD_CACHE entries; LRU if apps cycle through more words than that.
    words: RefCell<IdMap<Rc<ShapedWord>>>,
    glyphs: HashMap<(FaceId, GlyphId), Option<Glyph>>,
    /// [`Shape`]s by content, stored like glyphs in units of the view's larger side.
    shapes: IdMap<StoredShape>,
    /// Counts painted frames, to age `shapes`.
    frame: u64,
    /// Layouts by hash of (text, font, size, max width); `view` rebuilds the
    /// same strings every frame and taffy measures each label several times.
    layouts: RefCell<IdMap<Cached>>,
    pub(crate) outlines: Outlines,
}

impl Default for Text {
    fn default() -> Self {
        let t = Text {
            faces: RefCell::default(),
            fonts: Cell::new((Fonts::default(), [0; 4])),
            sizes: Cell::default(),
            rtl: Cell::default(),
            plans: RefCell::default(),
            buffer: RefCell::default(),
            words: RefCell::default(),
            glyphs: HashMap::new(),
            shapes: IdMap::default(),
            frame: 0,
            layouts: RefCell::default(),
            outlines: Outlines::default(),
        };
        t.resolve(Fonts::default());
        t
    }
}

/// Line box of `f` scaled to `size`: (ascent, descent below baseline, gap).
fn line_box(f: &Face, size: f32) -> (f32, f32, f32) {
    // ponytail: a font without line metrics gets a zero-height line.
    let l = f.metrics().h_line().unwrap_or_default();
    let s = size / f.units_per_em() as f32;
    (
        l.ascender.to_f32() * s,
        -l.descender.to_f32() * s,
        l.line_gap.to_f32() * s,
    )
}

/// Whether `s` has letters or marks written right to left.
pub(crate) fn has_rtl(s: &str) -> bool {
    !s.is_ascii()
        && s.chars().any(|c| {
            matches!(c, '\u{590}'..='\u{8ff}' | '\u{200f}' | '\u{202b}' | '\u{202e}'
                | '\u{2067}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
                | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
        })
}

/// Where a char of an unwrapped line is, and its `order` from the left.
#[derive(Clone, Copy, Default)]
pub(crate) struct CharBox {
    pub left: f32,
    pub right: f32,
    pub rtl: bool,
    pub order: usize,
}

/// Part of a word at one embedding level, or, without glyphs, a space.
struct Piece {
    /// The word's bytes in the whole string; empty for a space.
    word: std::ops::Range<usize>,
    level: Level,
    shaped: Option<Rc<ShapedWord>>,
    width: f32,
}

/// A word, or a part of one longer than a line.
struct Part<'a> {
    text: &'a str,
    /// After a space, which goes if the line breaks there.
    spaced: bool,
    /// Goes on with the word on a new line.
    cut: bool,
    last: bool,
}

/// Word `i` of a line, in the parts it was `split` into, if it was.
fn parts<'a>(
    i: usize,
    word: &'a str,
    split: Option<Vec<&'a str>>,
) -> impl Iterator<Item = Part<'a>> {
    let n = split.as_ref().map_or(1, Vec::len);
    let whole = split.is_none().then_some(word);
    let all = whole.into_iter().chain(split.into_iter().flatten());
    all.enumerate().map(move |(j, text)| Part {
        text,
        spaced: i > 0 && j == 0,
        cut: j > 0,
        last: j + 1 == n,
    })
}

/// The level piece `i` of a line is placed by: spaces at the line's end go by
/// the paragraph's direction.
fn seen_level(line: &[Piece], para: Level, i: usize) -> Level {
    match line[i..].iter().any(|p| p.shaped.is_some()) {
        true => line[i].level,
        false => para,
    }
}

/// The pieces of a line in the order they are seen, left to right.
fn visual(line: &[Piece], para: Level) -> Vec<usize> {
    let levels: Vec<Level> = (0..line.len()).map(|i| seen_level(line, para, i)).collect();
    ParagraphBidiInfo::reorder_visual(&levels)
}

/// Painted frames a shape survives without being drawn.
const SHAPE_GRACE: u64 = 600;
const WORD_CACHE: usize = 4096;
/// Longer words, such as URLs, rarely repeat and are shaped uncached, which
/// keeps the cache under WORD_CACHE × this many bytes of text.
const CACHED_WORD: usize = 64;

impl Text {
    /// Frees the frame-scoped outlines; the runtime calls this before painting.
    pub(crate) fn begin_frame(&mut self) {
        self.outlines.begin_frame();
        self.frame += 1;
        let (frame, outlines) = (self.frame, &mut self.outlines);
        self.shapes.retain(|_, s| {
            let keep = frame - s.drawn < SHAPE_GRACE;
            if !keep && let Some((_, block)) = s.stored.take() {
                outlines.free(block);
            }
            keep
        });
    }

    /// `size` in logical px, by the theme of the widget being measured,
    /// painted or sent an event.
    pub fn px(&self, size: TextSize) -> f32 {
        self.sizes.get().style(size).size
    }

    /// What the last [`use_type`](Self::use_type) set.
    pub(crate) fn current_type(&self) -> Type {
        (self.fonts.get().0, self.sizes.get(), self.rtl.get())
    }

    /// What the named fonts and sizes mean, and which way the interface
    /// reads, from here on.
    pub(crate) fn use_type(&self, (fonts, sizes, rtl): Type) {
        self.sizes.set(sizes);
        self.rtl.set(rtl);
        self.use_fonts(fonts);
    }

    #[cfg(test)]
    pub(crate) fn set_rtl(&self, rtl: bool) {
        self.rtl.set(rtl);
    }

    /// Which way the interface of the widget being measured, painted or sent
    /// an event reads.
    pub fn direction(&self) -> Direction {
        match self.rtl.get() {
            true => Direction::Rtl,
            false => Direction::Ltr,
        }
    }

    /// `r`, placed in `within` for an interface that reads left to right, where
    /// the current one has it.
    pub(crate) fn mirror(&self, within: Rect, r: Rect) -> Rect {
        match self.rtl.get() {
            true => Rect::new(2.0 * within.x + within.w - r.x - r.w, r.y, r.w, r.h),
            false => r,
        }
    }

    /// [`mirror`](Self::mirror) for a point, e.g. the pointer's.
    pub(crate) fn mirror_x(&self, within: Rect, x: f32) -> f32 {
        self.mirror(within, Rect::new(x, 0.0, 0.0, 0.0)).x
    }

    fn use_fonts(&self, f: Fonts) {
        if self.fonts.get().0 != f {
            self.resolve(f);
        }
    }

    fn resolve(&self, f: Fonts) {
        let slanted = |own: Option<Font>, from: Font| match own {
            Some(f) => self.load(f, 0.0),
            None => self.load(from, SLANT),
        };
        let faces = [
            self.load(f.regular, 0.0),
            self.load(f.bold, 0.0),
            slanted(f.italic, f.regular),
            slanted(f.bold_italic, f.bold),
        ];
        self.fonts.set((f, faces));
    }

    pub(crate) fn face_id(&self, font: Font) -> FaceId {
        let named = [Font::DEFAULT, Font::BOLD, Font::ITALIC, Font::BOLD_ITALIC];
        match named.iter().position(|&n| n == font) {
            Some(i) => self.fonts.get().1[i],
            None => self.load(font, 0.0),
        }
    }

    fn load(&self, font: Font, slant: f32) -> FaceId {
        let data = font.0.as_ptr();
        let mut faces = self.faces.borrow_mut();
        if let Some(i) = (faces.iter()).position(|f| f.data == data && f.slant == slant) {
            return i;
        }
        let face = Face::new(font.0, 0).unwrap_or_else(|| {
            log::warn!("invalid font data, using the default font");
            faces[0].face.clone()
        });
        faces.push(Loaded { data, slant, face });
        faces.len() - 1
    }

    /// Baseline below the top of a line, logical px: text drawn at `y` sits
    /// on `y + ascent`, e.g. to line a label up with a chart's tick.
    pub fn ascent(&self, font: Font, size: impl Into<TextSize>) -> f32 {
        self.line(self.face_id(font), self.style(size)).0
    }

    /// Height of one line, logical px.
    pub fn line_height(&self, font: Font, size: impl Into<TextSize>) -> f32 {
        self.line(self.face_id(font), self.style(size)).1
    }

    fn style(&self, size: impl Into<TextSize>) -> TextStyle {
        self.sizes.get().style(size.into())
    }

    /// Baseline below the top of a line, and the line's height.
    fn line(&self, face: FaceId, style: TextStyle) -> (f32, f32) {
        let (a, d, g) = line_box(&self.faces.borrow()[face].face, style.size);
        let own = a + d + g;
        let height = style.line.unwrap_or(own);
        (a + (height - own) / 2.0, height)
    }

    /// `s` cut to fit `max_lines` lines of `max_width`, ending in "…" when
    /// cut. Words longer than a line are cut too.
    // ponytail: binary search shapes ~log2(graphemes) candidates per call; cache by (s, width) if it shows up in profiles.
    pub fn truncate<'a>(
        &self,
        s: &'a str,
        font: Font,
        size: impl Into<TextSize>,
        max_width: f32,
        max_lines: usize,
    ) -> Cow<'a, str> {
        let size = size.into();
        // Layout heights are whole lines, rounded up.
        let max_height = self.line_height(font, size) * max_lines as f32 + 1.0;
        let fits = |t: &str| {
            let l = self.layout(t, font, size, Some(max_width));
            l.width <= max_width && l.height <= max_height
        };
        if fits(s) {
            return Cow::Borrowed(s);
        }
        let cut = |end: usize| format!("{}…", s[..end].trim_end());
        // Longest grapheme prefix that fits with the ellipsis.
        let ends: Vec<usize> = s.grapheme_indices(true).map(|(i, _)| i).collect();
        let n = ends.partition_point(|&e| fits(&cut(e)));
        Cow::Owned(cut(ends[n.saturating_sub(1)]))
    }

    fn space(&self, face: FaceId, size: f32) -> f32 {
        let f = &self.faces.borrow()[face].face;
        let g = f.charmap().map_unicode(' ').unwrap_or_default();
        f.glyph_metrics().h_advance(g) * size / f.units_per_em() as f32
    }

    /// Appends `word` (no spaces or newlines) at `size` from x = 0, and the
    /// (byte, x) where each cluster starts; returns its advance.
    fn word(
        &self,
        face: FaceId,
        word: &str,
        size: f32,
        glyphs: &mut Vec<PositionedGlyph>,
        clusters: &mut Vec<(usize, f32)>,
    ) -> f32 {
        let w = self.shaped(face, word, None);
        glyphs.extend(w.glyphs.iter().map(|g| PositionedGlyph {
            face: g.face,
            id: g.id,
            x: g.x * size,
            y: g.y * size,
        }));
        clusters.extend(w.clusters.iter().map(|&(b, x)| (b, x * size)));
        w.advance * size
    }

    /// `word` shaped at size 1, right to left or not; `None` goes by its script.
    fn shaped(&self, face: FaceId, word: &str, rtl: Option<bool>) -> Rc<ShapedWord> {
        let key = crate::idmap::hash((face, word, rtl));
        if let Some(w) = self.words.borrow().get(&key)
            && w.text == word
        {
            return w.clone();
        }
        let w = Rc::new(self.shape_word(face, word, rtl));
        if word.len() > CACHED_WORD {
            return w;
        }
        let mut words = self.words.borrow_mut();
        if words.len() >= WORD_CACHE {
            words.clear();
        }
        words.insert(key, w.clone());
        w
    }

    /// Shapes `word` at size 1. Chars `face` lacks use the default font.
    fn shape_word(&self, face: FaceId, word: &str, rtl: Option<bool>) -> ShapedWord {
        let (mut glyphs, mut clusters) = (Vec::new(), Vec::new());
        let faces = self.faces.borrow();
        // ponytail: fallback picks a font per char, so a mark can split from its base.
        let pick = |c: char| {
            [face, 0]
                .into_iter()
                .find(|&f| faces[f].face.charmap().map_unicode(c).is_some())
                .unwrap_or(face)
        };
        let mut runs: Vec<(FaceId, usize, usize)> = Vec::new();
        for (i, c) in word.char_indices() {
            let f = pick(c);
            match runs.last_mut() {
                Some((rf, _, end)) if *rf == f => *end = i + c.len_utf8(),
                _ => runs.push((f, i, i + c.len_utf8())),
            }
        }
        if rtl == Some(true) {
            runs.reverse();
        }
        let mut buf = self.buffer.borrow_mut();
        let mut x = 0.0;
        for (f, start, end) in runs {
            let font = &faces[f].face;
            let mut b = buf.take().unwrap_or_default();
            b.push_str(&word[start..end]);
            if let Some(rtl) = rtl {
                b.set_direction(match rtl {
                    true => harfrust::Direction::RightToLeft,
                    false => harfrust::Direction::LeftToRight,
                });
            }
            b.guess_segment_properties();
            let plan = self.plan(f, font, &b);
            harfrust::shape(
                &ShaperFont::new(font),
                &mut b,
                ShapeOptions::new().plan(Some(&plan)),
            )
            .expect("shape with a matching plan");
            let s = 1.0 / font.units_per_em() as f32;
            for (info, pos) in b.glyph_infos().iter().zip(b.glyph_positions()) {
                let byte = start + info.cluster as usize;
                if clusters.last().is_none_or(|&(c, _)| c != byte) {
                    clusters.push((byte, x));
                }
                glyphs.push(PositionedGlyph {
                    face: f,
                    id: GlyphId::new(info.glyph_id),
                    x: x + pos.x_offset as f32 * s,
                    y: -pos.y_offset as f32 * s,
                });
                x += pos.x_advance as f32 * s;
            }
            b.clear();
            *buf = Some(b);
        }
        ShapedWord {
            text: word.to_owned(),
            glyphs,
            clusters,
            advance: x,
        }
    }

    fn plan(&self, face: FaceId, font: &Face, b: &Buffer) -> Rc<ShapePlan> {
        let key = ShapePlanKey::new(font, b.script(), b.direction());
        let mut plans = self.plans.borrow_mut();
        if let Some((_, p)) = plans.iter().find(|(f, p)| *f == face && key.matches(p)) {
            return p.clone();
        }
        let p = Rc::new(ShapePlan::new(font, b.direction(), b.script(), None, &[]));
        plans.push((face, p.clone()));
        p
    }

    /// Greedy word wrap at spaces and explicit newlines, and inside a word
    /// longer than a line, e.g. a URL; each word is shaped on its own. Mixed directions are ordered by the Unicode bidirectional
    /// algorithm, each line going by its first letter, or by
    /// [`direction`](Self::direction) if it has none; numbers alone read left
    /// to right. Lines start at the right
    /// in a right-to-left interface. Cached until a frame passes without it
    /// being used.
    pub fn layout(
        &self,
        s: &str,
        font: Font,
        size: impl Into<TextSize>,
        max_width: Option<f32>,
    ) -> Rc<TextLayout> {
        let (face, style) = (self.face_id(font), self.style(size));
        let key = crate::idmap::hash((s, face, style, max_width.map(f32::to_bits), self.rtl.get()));
        if let Some(c) = self.layouts.borrow().get(&key)
            && c.text == s
        {
            c.used.set(true);
            return c.layout.clone();
        }
        let layout = Rc::new(self.shape(s, face, style, max_width, None));
        self.layouts.borrow_mut().insert(
            key,
            Cached {
                text: s.to_owned(),
                layout: layout.clone(),
                used: Cell::new(true),
            },
        );
        layout
    }

    /// Outline of `c` at `size` px (no shaping), pen at the origin on the
    /// baseline, y down. Falls back to the default font like `layout`.
    pub fn glyph_path(&self, font: Font, c: char, size: f32) -> Option<Path> {
        let face = self.face_id(font);
        let faces = self.faces.borrow();
        let (f, id) = [face, 0]
            .into_iter()
            .find_map(|f| Some((f, faces[f].face.charmap().map_unicode(c)?)))?;
        Some(scaled(
            crate::outline::contours(&faces[f].face, id, faces[f].slant)?,
            size,
            [0.0; 2],
        ))
    }

    /// `s` shaped like [`Text::layout`] without wrapping, as one outline per
    /// glyph placed in the layout's box (top left at the origin, y down):
    /// for text drawn along a curve or packed into other geometry. Spaces
    /// have no outline.
    pub fn glyph_paths(&self, s: &str, font: Font, size: f32) -> Vec<Path> {
        let layout = self.layout(s, font, size, None);
        let faces = self.faces.borrow();
        let outline = |g: &PositionedGlyph| {
            let f = &faces[g.face];
            crate::outline::contours(&f.face, g.id, f.slant)
        };
        (layout.glyphs.iter())
            .filter_map(|g| Some(scaled(outline(g)?, size, [g.x, g.y])))
            .collect()
    }

    /// Drops cached layouts not used since the last call; the runtime calls
    /// this once per frame.
    pub fn end_frame(&self) {
        self.layouts
            .borrow_mut()
            .retain(|_, c| c.used.replace(false));
    }

    /// Where [`layout`](Self::layout) puts each word and line of `s`, at
    /// exact (unrounded) positions: to highlight, hit-test or animate words.
    /// Not cached, unlike `layout`.
    pub fn wrap(
        &self,
        s: &str,
        font: Font,
        size: impl Into<TextSize>,
        max_width: Option<f32>,
    ) -> Wrapped {
        let mut out = Wrapped::default();
        let (face, style) = (self.face_id(font), self.style(size));
        self.shape(s, face, style, max_width, Some(&mut out));
        out
    }

    /// `word` cut into parts no wider than `max`, as `width` gives them from
    /// their first byte and text, or `None` if it fits. A line narrower than a letter leaves it whole.
    fn split_word<'a>(
        &self,
        word: &'a str,
        size: f32,
        max: f32,
        width: impl Fn(usize, &str) -> f32,
    ) -> Option<Vec<&'a str>> {
        // Hardly a letter is wider than 1.5 em: most words need no measuring.
        if max < size || word.len() as f32 * size * 1.5 <= max || width(0, word) <= max {
            return None;
        }
        // Nor narrower than an eighth.
        let most = (8.0 * max / size) as usize + 1;
        let (mut parts, mut rest) = (Vec::new(), word);
        while !rest.is_empty() {
            let ends: Vec<usize> = (rest.grapheme_indices(true).take(most))
                .map(|(i, g)| i + g.len())
                .collect();
            let at = word.len() - rest.len();
            let n = (ends.partition_point(|&e| width(at, &rest[..e]) <= max)).max(1);
            let (part, after) = rest.split_at(ends[n - 1]);
            parts.push(part);
            rest = after;
        }
        Some(parts)
    }

    /// Lays out `s`, recording words and lines into `out` when given.
    fn shape(
        &self,
        s: &str,
        face: FaceId,
        style: TextStyle,
        max_width: Option<f32>,
        mut out: Option<&mut Wrapped>,
    ) -> TextLayout {
        if self.rtl.get() || has_rtl(s) {
            return self.shape_bidi(s, face, style, max_width, out);
        }
        let ((ascent, lh), size) = (self.line(face, style), style.size);
        let space = self.space(face, size);
        let max = max_width.unwrap_or(f32::INFINITY);
        let (mut glyphs, mut clusters) = (Vec::new(), Vec::new());
        let mut width: f32 = 0.0;
        let mut y = ascent;
        // Byte offset of the current word; each word or line ends in one byte.
        let mut at = 0;
        for line in s.split('\n') {
            let mut x = 0.0;
            let (mut start, mut end) = (at, at);
            let mut wrapped = false;
            let parts = line.split(' ').enumerate().flat_map(|(i, word)| {
                let width = |_: usize, w: &str| self.shaped(face, w, None).advance * size;
                parts(i, word, self.split_word(word, size, max, width))
            });
            for Part {
                text: word,
                spaced,
                cut,
                last,
            } in parts
            {
                let first = glyphs.len();
                clusters.clear();
                let ww = self.word(face, word, size, &mut glyphs, &mut clusters);
                if cut || spaced && x + space + ww > max {
                    if let Some(o) = out.as_deref_mut() {
                        o.lines.push(TextLine {
                            range: start..end,
                            baseline: y,
                            width: x,
                        });
                    }
                    width = width.max(x);
                    x = 0.0;
                    y += lh;
                    (start, end, wrapped) = (at, at, true);
                } else if spaced {
                    x += space;
                }
                for g in &mut glyphs[first..] {
                    g.x += x;
                    g.y += y;
                }
                if let Some(o) = out.as_deref_mut()
                    && !word.is_empty()
                {
                    let rect = Rect::new(x, y - ascent, ww, lh);
                    let line = o.lines.len();
                    o.words.push(TextWord {
                        range: at..at + word.len(),
                        rect,
                        line,
                    });
                    if std::mem::take(&mut wrapped) {
                        start = at;
                    }
                    end = at + word.len();
                }
                x += ww;
                at += word.len() + usize::from(last);
            }
            if let Some(o) = out.as_deref_mut() {
                o.lines.push(TextLine {
                    range: start..end,
                    baseline: y,
                    width: x,
                });
            }
            width = width.max(x);
            y += lh;
        }
        TextLayout {
            glyphs,
            width: width.ceil(),
            height: (y - ascent).ceil(),
        }
    }

    /// The direction of a paragraph and the embedding level of each byte.
    fn levels(&self, text: &str) -> (Level, Vec<Level>) {
        let base = match self.rtl.get() {
            true => Level::rtl(),
            false => Level::ltr(),
        };
        let para = match unicode_bidi::get_base_direction(text) {
            unicode_bidi::Direction::Ltr => Level::ltr(),
            unicode_bidi::Direction::Rtl => Level::rtl(),
            // A number keeps its sign in front and its groups in order.
            // Letters may still be there, isolated as Fluent does with values.
            _ if text.contains(char::is_numeric) && !text.contains(char::is_alphabetic) => {
                Level::ltr()
            }
            unicode_bidi::Direction::Mixed => base,
        };
        (para, ParagraphBidiInfo::new(text, Some(para)).levels)
    }

    /// Whether the paragraph `text` reads right to left.
    pub(crate) fn reads_rtl(&self, text: &str) -> bool {
        (self.rtl.get() || has_rtl(text)) && self.levels(text).0.is_rtl()
    }

    /// `word`, at byte `at` of the whole string, cut where its level changes.
    fn pieces(
        &self,
        face: FaceId,
        size: f32,
        word: &str,
        at: usize,
        levels: &[Level],
    ) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut start = 0;
        for (b, _) in word.char_indices().skip(1).chain([(word.len(), ' ')]) {
            if b > start && (b == word.len() || levels[b] != levels[start]) {
                let level = levels[start];
                let w = self.shaped(face, &word[start..b], Some(level.is_rtl()));
                pieces.push(Piece {
                    word: at..at + word.len(),
                    level,
                    width: w.advance * size,
                    shaped: Some(w),
                });
                start = b;
            }
        }
        pieces
    }

    /// Where [`layout`](Self::layout) puts each char of `s`, unwrapped, and
    /// the width they are placed in. A cluster's width is split evenly among
    /// its chars, so carets land inside ligatures.
    pub(crate) fn char_boxes(&self, s: &str, font: Font, size: f32) -> (Vec<CharBox>, f32) {
        let face = self.face_id(font);
        let space = self.space(face, size);
        let mut pieces: Vec<Piece> = Vec::new();
        let bidi = self.rtl.get() || has_rtl(s);
        let (para, levels) = match bidi {
            true => self.levels(s),
            false => (Level::ltr(), Vec::new()),
        };
        let mut at = 0;
        for (i, word) in s.split(' ').enumerate() {
            if i > 0 {
                pieces.push(Piece {
                    word: at..at,
                    level: levels.get(at - 1).copied().unwrap_or(para),
                    shaped: None,
                    width: space,
                });
            }
            if bidi {
                pieces.append(&mut self.pieces(face, size, word, at, &levels[at..]));
            } else if !word.is_empty() {
                let w = self.shaped(face, word, None);
                pieces.push(Piece {
                    word: at..at + word.len(),
                    level: para,
                    width: w.advance * size,
                    shaped: Some(w),
                });
            }
            at += word.len() + 1;
        }
        // Index of each piece's first char.
        let mut starts = Vec::with_capacity(pieces.len());
        let mut n = 0;
        for p in &pieces {
            starts.push(n);
            n += p.shaped.as_ref().map_or(1, |w| w.text.chars().count());
        }
        let mut out = vec![CharBox::default(); n];
        let mut order = 0;
        let width: f32 = pieces.iter().map(|p| p.width).sum();
        let (mut x, width) = match self.rtl.get() {
            true => (width.ceil() - width, width.ceil()),
            false => (0.0, width),
        };
        for i in visual(&pieces, para) {
            let p = &pieces[i];
            let rtl = seen_level(&pieces, para, i).is_rtl();
            let Some(w) = &p.shaped else {
                out[starts[i]] = CharBox {
                    left: x,
                    right: x + p.width,
                    rtl,
                    order,
                };
                order += 1;
                x += p.width;
                continue;
            };
            let mut bytes: Vec<usize> = w.clusters.iter().map(|c| c.0).collect();
            bytes.sort_unstable();
            for (k, &(b, cx)) in w.clusters.iter().enumerate() {
                let end = bytes.partition_point(|&o| o <= b);
                let end = bytes.get(end).copied().unwrap_or(w.text.len());
                let next = w.clusters.get(k + 1).map_or(p.width, |c| c.1 * size);
                let (left, right) = (x + cx * size, x + next);
                let first = starts[i] + w.text[..b].chars().count();
                let n = w.text[b..end].chars().count();
                let edge = |j: usize| match j == n {
                    true => right,
                    false => left + (right - left) * j as f32 / n as f32,
                };
                for j in 0..n {
                    let char = if rtl { n - 1 - j } else { j };
                    out[first + char] = CharBox {
                        left: edge(j),
                        right: edge(j + 1),
                        rtl,
                        order,
                    };
                    order += 1;
                }
            }
            x += p.width;
        }
        (out, width)
    }

    /// [`shape`](Self::shape) for text with a right-to-left part or place:
    /// breaks lines in reading order, then puts each line's pieces in the
    /// order they are seen.
    fn shape_bidi(
        &self,
        s: &str,
        face: FaceId,
        style: TextStyle,
        max_width: Option<f32>,
        mut out: Option<&mut Wrapped>,
    ) -> TextLayout {
        let ((ascent, lh), size) = (self.line(face, style), style.size);
        let space = self.space(face, size);
        let max = max_width.unwrap_or(f32::INFINITY);
        struct Line {
            pieces: Vec<Piece>,
            para: Level,
            range: std::ops::Range<usize>,
            width: f32,
        }
        let mut lines: Vec<Line> = Vec::new();
        let mut at = 0;
        for text in s.split('\n') {
            let (para, levels) = self.levels(text);
            let (first, mut wrapped) = (at, false);
            let line = |at: usize| Line {
                pieces: Vec::new(),
                para,
                range: at..at,
                width: 0.0,
            };
            let mut l = line(at);
            let mut start = 0;
            let parts = text.split(' ').enumerate().flat_map(|(i, word)| {
                let from = start;
                start += word.len() + 1;
                let width = |at: usize, w: &str| {
                    let p = self.pieces(face, size, w, 0, &levels[from + at..]);
                    p.iter().map(|p| p.width).sum()
                };
                parts(i, word, self.split_word(word, size, max, width))
            });
            for Part {
                text: word,
                spaced,
                cut,
                last,
            } in parts
            {
                let from = at - first;
                let mut pieces = self.pieces(face, size, word, at, &levels[from..]);
                let ww: f32 = pieces.iter().map(|p| p.width).sum();
                if cut || spaced && l.width + space + ww > max {
                    lines.push(std::mem::replace(&mut l, line(at)));
                    wrapped = true;
                } else if spaced {
                    l.width += space;
                    l.pieces.push(Piece {
                        word: at..at,
                        level: levels[from - 1],
                        shaped: None,
                        width: space,
                    });
                }
                if !word.is_empty() {
                    if std::mem::take(&mut wrapped) {
                        l.range.start = at;
                    }
                    l.range.end = at + word.len();
                }
                l.width += ww;
                l.pieces.append(&mut pieces);
                at += word.len() + usize::from(last);
            }
            lines.push(l);
        }

        let width = lines.iter().fold(0.0f32, |w, l| w.max(l.width)).ceil();
        let mut glyphs = Vec::new();
        let mut y = ascent;
        for (n, l) in lines.iter().enumerate() {
            let mut x = match self.rtl.get() {
                true => width - l.width,
                false => 0.0,
            };
            let mut words: Vec<TextWord> = Vec::new();
            for i in visual(&l.pieces, l.para) {
                let p = &l.pieces[i];
                if let Some(w) = &p.shaped {
                    glyphs.extend(w.glyphs.iter().map(|g| PositionedGlyph {
                        face: g.face,
                        id: g.id,
                        x: x + g.x * size,
                        y: y + g.y * size,
                    }));
                    if out.is_some() {
                        let rect = Rect::new(x, y - ascent, p.width, lh);
                        match words.iter_mut().find(|w| w.range == p.word) {
                            Some(w) => w.rect = w.rect.union(&rect),
                            None => words.push(TextWord {
                                range: p.word.clone(),
                                rect,
                                line: n,
                            }),
                        }
                    }
                }
                x += p.width;
            }
            if let Some(o) = out.as_deref_mut() {
                words.sort_by_key(|w| w.range.start);
                o.words.append(&mut words);
                o.lines.push(TextLine {
                    range: l.range.clone(),
                    baseline: y,
                    width: l.width,
                });
            }
            y += lh;
        }
        TextLayout {
            glyphs,
            width,
            height: (y - ascent).ceil(),
        }
    }

    /// x of every char boundary on one unwrapped line; `chars + 1` entries,
    /// matching `layout`'s spacing. A cluster's width is split evenly among
    /// its chars, so carets land inside ligatures.
    pub(crate) fn caret_stops(&self, s: &str, font: Font, size: f32) -> Vec<f32> {
        let face = self.face_id(font);
        let space = self.space(face, size);
        let (mut glyphs, mut clusters) = (Vec::new(), Vec::new());
        let mut out = Vec::with_capacity(s.len() + 1);
        let mut x = 0.0;
        for (i, word) in s.split(' ').enumerate() {
            if i > 0 {
                out.push(x);
                x += space;
            }
            clusters.clear();
            let w = self.word(face, word, size, &mut glyphs, &mut clusters);
            clusters.sort_by_key(|c| c.0);
            for (k, &(b, cx)) in clusters.iter().enumerate() {
                let (end, ex) = clusters.get(k + 1).copied().unwrap_or((word.len(), w));
                let n = word[b..end].chars().count();
                out.extend((0..n).map(|j| x + cx + (ex - cx) * j as f32 / n as f32));
            }
            x += w;
        }
        out.push(x);
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &mut self,
        s: &str,
        font: Font,
        size: impl Into<TextSize>,
        max_width: Option<f32>,
        origin: (f32, f32),
        color: Color,
        clip: Rect,
        scene: &mut Scene,
    ) {
        let size = size.into();
        let px = self.px(size);
        for g in &self.layout(s, font, size, max_width).glyphs {
            let Some(gl) = self.glyph(g.face, g.id) else {
                continue;
            };
            let r = Rect::new(
                origin.0 + g.x + gl.plane.x * px,
                origin.1 + g.y + gl.plane.y * px,
                gl.plane.w * px,
                gl.plane.h * px,
            );
            scene.glyph(r, gl.em, color, clip, gl.bands, None);
        }
    }

    /// Draws `s` with its baseline along `points`; see `PaintCx::text_along`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_along(
        &mut self,
        s: &str,
        font: Font,
        size: TextSize,
        color: Color,
        points: &[Point],
        origin: (f32, f32),
        clip: Rect,
        scene: &mut Scene,
    ) {
        let Some(track) = Track::new(points) else {
            return;
        };
        let (px, base) = (self.px(size), self.ascent(font, size));
        for g in &self.layout(s, font, size, None).glyphs {
            let Some(gl) = self.glyph(g.face, g.id) else {
                continue;
            };
            let (w, h) = (gl.plane.w * px, gl.plane.h * px);
            // The glyph's middle, along the line and to its right.
            let x = origin.0 + g.x + gl.plane.x * px + w / 2.0;
            let y = origin.1 + g.y - base + gl.plane.y * px + h / 2.0;
            let Some((p, [cos, sin])) = track.place(x, w) else {
                continue;
            };
            let (cx, cy) = (p[0] - sin * y, p[1] + cos * y);
            let r = Rect::new(cx - w / 2.0, cy - h / 2.0, w, h);
            match sin.abs() < 1e-5 && cos > 0.0 {
                true => scene.glyph(r, gl.em, color, clip, gl.bands, None),
                false => scene.turned_glyph(r, gl.em, color, clip, gl.bands, [cos, sin], px),
            }
        }
    }

    /// Draws `shape` with its view box mapped onto `r`.
    pub(crate) fn draw_shape(
        &mut self,
        shape: &Shape,
        r: Rect,
        color: Color,
        clip: Rect,
        scene: &mut Scene,
    ) {
        let d = &shape.0;
        let v = d.view;
        let span = v.w.max(v.h);
        if span <= 0.0 {
            return;
        }
        let entry = self.shapes.entry(d.key).or_insert_with(|| {
            // Unit box, y up, like glyph em space.
            let unit = d
                .path
                .contours
                .iter()
                .flatten()
                .map(|q| q.map(|[x, y]| [(x - v.x) / span, (v.y + v.h - y) / span]));
            // Room for the antialiased edge of shapes that touch the view box.
            let stored = self.outlines.store(unit.collect(), 0.02).map(|(g, block)| {
                let [x0, y0, x1, y1] = g.bbox;
                let glyph = Glyph {
                    em: [x0, y1, x1, y0],
                    plane: Rect::new(x0, y0, x1 - x0, y1 - y0),
                    bands: [g.header as f32, g.bands_h as f32, g.bands_v as f32],
                };
                (glyph, block)
            });
            StoredShape { stored, drawn: 0 }
        });
        entry.drawn = self.frame;
        let Some((g, _)) = &entry.stored else { return };
        // Unit box to `r`; `plane` holds the bbox, y up.
        let (sx, sy) = (r.w * span / v.w, r.h * span / v.h);
        let top = v.h / span - (g.plane.y + g.plane.h);
        let q = Rect::new(
            r.x + g.plane.x * sx,
            r.y + top * sy,
            g.plane.w * sx,
            g.plane.h * sy,
        );
        scene.glyph(q, g.em, color, clip, g.bands, None);
    }

    fn glyph(&mut self, face: FaceId, id: GlyphId) -> Option<Glyph> {
        if let Some(g) = self.glyphs.get(&(face, id)) {
            return *g;
        }
        let f = &self.faces.get_mut()[face];
        let g = self.outlines.add(&f.face, id, f.slant).map(|g| {
            let [x0, y0, x1, y1] = g.bbox;
            Glyph {
                em: [x0, y1, x1, y0],
                plane: Rect::new(x0, -y1, x1 - x0, y1 - y0),
                bands: [g.header as f32, g.bands_h as f32, g.bands_v as f32],
            }
        });
        self.glyphs.insert((face, id), g);
        g
    }
}

/// Words of both directions, long ones, accents, emoji, spaces and line breaks.
#[cfg(test)]
pub(crate) fn mixed_text() -> impl proptest::strategy::Strategy<Value = String> {
    use proptest::prelude::*;
    let part = prop_oneof![
        4 => Just(" "),
        1 => Just("\n"),
        8 => proptest::sample::select(vec![
            "a", "word", "extraordinarily", "https://example.org/a/b", "e\u{301}", "ü",
            "אב", "שלום", "אבגדהוזחטיכלמנ", "سلام", "لا", "12", "3,5", "(", ")", ".", "👍", "-",
        ]),
    ];
    proptest::collection::vec(part, 0..14).prop_map(|p| p.concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn words_and_lines_follow_the_wrap() {
        let t = Text::default();
        let s = "one two three\nfour";
        let one_two = t.layout("one two", Font::DEFAULT, 16.0, None).width;
        let l = t.wrap(s, Font::DEFAULT, 16.0, Some(one_two));
        let words: Vec<&str> = l.words.iter().map(|w| &s[w.range.clone()]).collect();
        assert_eq!(words, ["one", "two", "three", "four"]);
        let lines: Vec<&str> = l.lines.iter().map(|l| &s[l.range.clone()]).collect();
        assert_eq!(lines, ["one two", "three", "four"]);
        let lh = t.line_height(Font::DEFAULT, 16.0);
        let w = &l.words;
        assert_eq!((w[2].line, w[2].rect.x, w[2].rect.y), (1, 0.0, lh));
        assert_eq!(l.lines[1].baseline - l.lines[0].baseline, lh);
        let first = &l.lines[0];
        assert_eq!(w[1].rect.x + w[1].rect.w, first.width, "exact, not rounded");
        assert!(first.width <= one_two && one_two - first.width < 1.0);

        let s = "a  b";
        let l = t.wrap(s, Font::DEFAULT, 16.0, None);
        let words: Vec<_> = l.words.iter().map(|w| w.range.clone()).collect();
        assert_eq!(words, [0..1, 3..4], "runs of spaces make no words");
        assert_eq!(l.lines[0].range, 0..4);
    }

    #[test]
    fn invalid_font_falls_back_to_the_default_once() {
        static BAD: [u8; 3] = *b"bad";
        let t = Text::default();
        let expected = t.line_height(Font::DEFAULT, 16.0);
        let before = t.faces.borrow().len();
        assert_eq!(t.line_height(Font(&BAD), 16.0), expected);
        t.line_height(Font(&BAD), 16.0);
        assert_eq!(t.faces.borrow().len(), before + 1, "parsed once");
    }

    #[test]
    fn wraps_at_width() {
        let t = Text::default();
        let one = t.layout("hello world", Font::DEFAULT, 20.0, None);
        assert_eq!(one.height, t.line_height(Font::DEFAULT, 20.0).ceil());
        let two = t.layout("hello world", Font::DEFAULT, 20.0, Some(one.width - 1.0));
        assert!(two.height > one.height);
        assert!(two.width < one.width);
    }

    proptest! {
        #[test]
        fn wrapping_loses_nothing_and_keeps_to_the_width(
            s in mixed_text(),
            width in 20.0..200.0f32,
            rtl in any::<bool>(),
        ) {
            let t = Text::default();
            t.set_rtl(rtl);
            let w = t.wrap(&s, Font::DEFAULT, 16.0, Some(width));
            let mut at = 0;
            for l in &w.lines {
                prop_assert!(at <= l.range.start && l.range.start <= l.range.end);
                let skipped = &s[at..l.range.start];
                prop_assert!(skipped.chars().all(|c| c == ' ' || c == '\n'), "lost {skipped:?}");
                at = l.range.end;
                let line = &s[l.range.clone()];
                // Alone, a letter wider than the line sticks out.
                let one = line.graphemes(true).count() <= 1;
                prop_assert!(l.width <= width + 0.01 || one, "{line:?} is {} wide", l.width);
            }
            prop_assert!(s[at..].chars().all(|c| c == ' ' || c == '\n'), "lost {:?}", &s[at..]);
            for word in &w.words {
                prop_assert!(w.lines[word.line].range.start <= word.range.start);
                prop_assert!(word.range.end <= w.lines[word.line].range.end);
            }
            let l = t.layout(&s, Font::DEFAULT, 16.0, Some(width));
            let lines = t.line_height(Font::DEFAULT, 16.0) * w.lines.len() as f32;
            prop_assert_eq!(l.height, lines.ceil());
        }

        #[test]
        fn cut_text_fits(s in mixed_text(), width in 40.0..200.0f32, lines in 1..4usize) {
            let t = Text::default();
            let cut = t.truncate(&s, Font::DEFAULT, 16.0, width, lines);
            let l = t.layout(&cut, Font::DEFAULT, 16.0, Some(width));
            let most = t.line_height(Font::DEFAULT, 16.0) * lines as f32 + 1.0;
            prop_assert!(l.width <= width && l.height <= most, "{cut:?}");
        }
    }

    #[test]
    fn words_longer_than_a_line_break_inside() {
        let t = Text::default();
        for (rtl, s) in [
            (
                false,
                "see https://example.org/a/very/long/path/without/spaces ok",
            ),
            (
                true,
                "see https://example.org/a/very/long/path/without/spaces ok",
            ),
            (false, "אב אבגדהוזחטיכלמנסעפצקרשתאבגדהוזחטיכלמנ אב"),
        ] {
            t.set_rtl(rtl);
            let w = t.wrap(s, Font::DEFAULT, 20.0, Some(120.0));
            assert!(w.lines.len() > 3, "{}", w.lines.len());
            assert!(w.lines.iter().all(|l| l.width <= 120.0), "{:?}", w.lines);
            let joined: Vec<&str> = w.lines.iter().map(|l| &s[l.range.clone()]).collect();
            assert_eq!(joined.concat().replace(' ', ""), s.replace(' ', ""));
            assert_eq!(Some(joined[0]), s.split(' ').next());
        }
        let narrow = t.layout("word", Font::DEFAULT, 20.0, Some(1.0));
        let one = t.layout("word", Font::DEFAULT, 20.0, None);
        assert_eq!(narrow.height, one.height, "whole in no space at all");
    }

    #[test]
    fn caret_stops_match_layout() {
        let t = Text::default();
        let s = "Ta ké";
        let stops = t.caret_stops(s, Font::DEFAULT, 20.0);
        assert_eq!(stops.len(), s.chars().count() + 1);
        assert!(stops.windows(2).all(|w| w[0] <= w[1]));
        let l = t.layout(s, Font::DEFAULT, 20.0, None);
        assert_eq!(stops[3], l.glyphs[2].x);
        assert_eq!(stops[5].ceil(), l.width);
        let lead = t.caret_stops("  a", Font::DEFAULT, 20.0);
        assert_eq!(
            lead[2],
            t.layout("  a", Font::DEFAULT, 20.0, None).glyphs[0].x
        );
    }

    #[test]
    fn layout_cache_hits_and_evicts_unused() {
        let t = Text::default();
        let a = t.layout("cached", Font::DEFAULT, 16.0, None);
        assert!(Rc::ptr_eq(
            &a,
            &t.layout("cached", Font::DEFAULT, 16.0, None)
        ));
        assert!(!Rc::ptr_eq(
            &a,
            &t.layout("cached", Font::DEFAULT, 17.0, None)
        ));
        t.end_frame();
        assert!(Rc::ptr_eq(
            &a,
            &t.layout("cached", Font::DEFAULT, 16.0, None)
        ));
        t.end_frame();
        t.end_frame();
        assert!(!Rc::ptr_eq(
            &a,
            &t.layout("cached", Font::DEFAULT, 16.0, None)
        ));
    }

    #[test]
    fn truncate_ends_cut_text_with_an_ellipsis() {
        let t = Text::default();
        let (f, size) = (Font::DEFAULT, 16.0);
        let w = |s: &str| t.layout(s, f, size, None).width;
        let s = "The quick brown fox jumps over the lazy dog";
        assert_eq!(t.truncate(s, f, size, 1000.0, 1), s);
        let max = w("The quick brown");
        let one = t.truncate(s, f, size, max, 1);
        // The longest prefix that fits with its ellipsis.
        assert_eq!(one, "The quick bro…");
        assert!(w(&one) <= max && w("The quick brow…") > max);
        let two = t.truncate(s, f, size, w("The quick brown"), 2);
        assert!(
            two.starts_with("The quick brown fox") && two.ends_with('…'),
            "{two}"
        );
        // A single word wider than the line is cut inside it.
        assert_eq!(
            t.truncate("Supercalifragilistic", f, size, w("Super…"), 1),
            "Super…"
        );
        assert_eq!(t.truncate("line\nbreak", f, size, 1000.0, 1), "line…");
    }

    fn square(side: f32) -> Shape {
        let sq = Path::polygon(&[[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]]);
        Shape::new(sq, Rect::new(0.0, 0.0, 24.0, 24.0))
    }

    fn draw(t: &mut Text, shape: &Shape) -> Scene {
        let mut scene = Scene::default();
        let all = Rect::new(0.0, 0.0, 100.0, 100.0);
        t.draw_shape(shape, all, Color::BLACK, all, &mut scene);
        scene
    }

    #[test]
    fn shaped_words_are_reused_and_scale_with_the_size() {
        let t = Text::default();
        let small = t.layout("alpha beta", Font::DEFAULT, 10.0, None);
        let words = t.words.borrow().len();
        assert_eq!(words, 2);
        let big = t.layout("beta alpha", Font::DEFAULT, 20.0, None);
        assert_eq!(t.words.borrow().len(), words, "no word shaped again");
        assert!((big.width - small.width * 2.0).abs() <= 2.0);
    }

    #[test]
    fn the_word_cache_skips_long_words_and_empties_when_full() {
        let t = Text::default();
        t.layout(&"x".repeat(CACHED_WORD + 1), Font::DEFAULT, 10.0, None);
        assert_eq!(t.words.borrow().len(), 0);
        let many: Vec<String> = (0..WORD_CACHE).map(|i| format!("w{i}")).collect();
        t.layout(&many.join(" "), Font::DEFAULT, 10.0, None);
        assert_eq!(t.words.borrow().len(), WORD_CACHE);
        t.layout("one more", Font::DEFAULT, 10.0, None);
        assert_eq!(t.words.borrow().len(), 2);
    }

    #[test]
    fn identical_shapes_share_their_storage() {
        let mut t = Text::default();
        draw(&mut t, &square(12.0));
        let stored = t.outlines.curves.len();
        for _ in 0..10 {
            t.begin_frame();
            draw(&mut t, &square(12.0));
        }
        assert_eq!(t.outlines.curves.len(), stored);
    }

    #[test]
    fn shapes_no_longer_drawn_give_their_storage_back() {
        let mut t = Text::default();
        let kept = square(1.0);
        let kept_at = draw(&mut t, &kept).instances[0].rect;
        for i in 0..SHAPE_GRACE * 3 {
            t.begin_frame();
            draw(&mut t, &kept);
            draw(&mut t, &square(2.0 + i as f32 / 100.0));
        }
        let peak = t.outlines.curves.len();
        for i in 0..SHAPE_GRACE * 3 {
            t.begin_frame();
            assert_eq!(draw(&mut t, &kept).instances[0].rect, kept_at);
            draw(&mut t, &square(1000.0 + i as f32 / 100.0));
        }
        assert_eq!(t.outlines.curves.len(), peak, "storage is reused");
    }

    #[test]
    fn shapes_are_stored_once_and_mapped_onto_the_rect() {
        let mut t = Text::default();
        // A 12×12 square in the middle of a 24×24 view.
        let sq = Path::polygon(&[[6.0, 6.0], [18.0, 6.0], [18.0, 18.0], [6.0, 18.0]]);
        let shape = Shape::new(sq, Rect::new(0.0, 0.0, 24.0, 24.0));
        let mut scene = Scene::default();
        let all = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        t.draw_shape(
            &shape,
            Rect::new(100.0, 50.0, 48.0, 48.0),
            Color::BLACK,
            all,
            &mut scene,
        );
        let stored = t.outlines.curves.len();
        t.draw_shape(
            &shape,
            Rect::new(0.0, 0.0, 240.0, 240.0),
            Color::BLACK,
            all,
            &mut scene,
        );
        assert_eq!(
            t.outlines.curves.len(),
            stored,
            "drawn again from the store"
        );
        // Twice the view's size: the square lands at 12..36 plus the edge padding.
        let [x, y, w, h] = scene.instances[0].rect;
        let pad = 0.02 * 48.0;
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(x, 112.0 - pad) && near(y, 62.0 - pad), "{x} {y}");
        assert!(
            near(w, 24.0 + 2.0 * pad) && near(h, 24.0 + 2.0 * pad),
            "{w} {h}"
        );
    }

    #[test]
    fn named_fonts_follow_the_fonts_in_use() {
        let t = Text::default();
        let width = |f| t.layout("Widths", f, 100.0, None).width;
        let (regular, bold) = (width(Font::DEFAULT), width(Font::BOLD));
        assert!(regular < bold);
        t.use_fonts(Fonts::new(Font::BOLD, Font::DEFAULT));
        assert_eq!((width(Font::DEFAULT), width(Font::BOLD)), (bold, regular));
        t.use_fonts(Fonts::default());
        assert_eq!(width(Font::DEFAULT), regular);
    }

    #[test]
    fn a_missing_italic_is_the_regular_one_slanted() {
        let t = Text::default();
        let ends = |f| {
            let p = t.glyph_path(f, 'l', 100.0).unwrap();
            let pts: Vec<_> = p.contours.into_iter().flatten().map(|q| q[0]).collect();
            let y = |a: f32, b: f32| a.total_cmp(&b);
            let top = *pts.iter().min_by(|a, b| y(a[1], b[1])).unwrap();
            let foot = *pts.iter().max_by(|a, b| y(a[1], b[1])).unwrap();
            (top, foot)
        };
        let ((up, _), (lean, foot)) = (ends(Font::DEFAULT), ends(Font::ITALIC));
        assert_eq!(up[1], lean[1]);
        assert!(lean[0] - foot[0] > 10.0, "{lean:?} {foot:?}");
        let width = |f| t.layout("l", f, 100.0, None).width;
        assert_eq!(width(Font::DEFAULT), width(Font::ITALIC));
        for c in t.glyph_path(Font::ITALIC, 'i', 100.0).unwrap().contours {
            for (i, q) in c.iter().enumerate() {
                assert_eq!(q[2], c[(i + 1) % c.len()][0], "a gap in the outline");
            }
            let top = |q: &Quad| (q[0][1] - q[2][1]).abs() < 1e-3;
            let leans = |q: &Quad| (q[2][0] - q[0][0]) / (q[0][1] - q[2][1]);
            for q in c.iter().filter(|q| !top(q)) {
                assert!((leans(q) - SLANT).abs() < 1e-3, "{q:?}");
            }
        }
    }

    #[test]
    fn missing_chars_fall_back_to_default_font() {
        const BOLD: Font = Font::BOLD;
        let t = Text::default();
        // U+1D5A0 is in DejaVu Sans but not in its bold cut.
        let l = t.layout("a\u{1d5a0}", BOLD, 20.0, None);
        let faces: Vec<_> = l.glyphs.iter().map(|g| g.face).collect();
        assert_eq!(faces, [1, 0]);
        assert!(l.glyphs[1].x > 0.0);
        let again = t.layout("a", Font(BOLD.0), 20.0, None);
        assert_eq!(again.glyphs[0].face, 1);
    }

    #[test]
    fn shapes_contextual_forms() {
        let t = Text::default();
        let ids = |s: &str| -> Vec<GlyphId> {
            let l = t.layout(s, Font::DEFAULT, 20.0, None);
            l.glyphs.iter().map(|g| g.id).collect()
        };
        // Arabic beh joins: isolated, then initial + final forms.
        let alone = ids("\u{628}");
        let pair = ids("\u{628}\u{628}");
        assert_eq!(pair.len(), 2);
        assert!(pair.iter().all(|g| *g != alone[0]), "{alone:?} {pair:?}");
        assert_ne!(pair[0], pair[1]);
    }

    #[test]
    fn carets_split_ligatures() {
        let t = Text::default();
        assert_eq!(t.layout("fi", Font::DEFAULT, 20.0, None).glyphs.len(), 1);
        let s = t.caret_stops("fi", Font::DEFAULT, 20.0);
        assert_eq!(s.len(), 3);
        assert!((s[1] - s[2] / 2.0).abs() < 1e-3, "{s:?}");
    }

    #[test]
    fn weights_morph_corner_to_corner() {
        let t = Text::default();
        let a = t.glyph_path(Font::DEFAULT, 'n', 100.0).unwrap();
        let b = t.glyph_path(Font::BOLD, 'n', 100.0).unwrap();
        let m = crate::anim::Morph::new(&a, &b);
        let (from, to) = (m.at(0.0), m.at(1.0));
        // Stem bottoms stay on the baseline, so they stay flat throughout.
        let on_base = |p: &[f32; 2]| p[1].abs() < 1e-3;
        for (p, q) in from.contours[0].iter().zip(&to.contours[0]) {
            assert_eq!(on_base(&p[0]), on_base(&q[0]), "{:?} -> {:?}", p[0], q[0]);
        }
        assert_eq!(
            from.contours[0].iter().filter(|q| on_base(&q[0])).count(),
            4
        );
    }

    #[test]
    fn glyph_paths_follow_the_layout() {
        let t = Text::default();
        let paths = t.glyph_paths("i i", Font::DEFAULT, 20.0);
        assert_eq!(paths.len(), 2, "the space has no outline");
        let x = |p: &Path| p.contours[0][0][0][0];
        let layout = t.layout("i i", Font::DEFAULT, 20.0, None);
        assert!(x(&paths[1]) - x(&paths[0]) > layout.width / 2.0);
        let single = t.glyph_path(Font::DEFAULT, 'i', 20.0).unwrap();
        assert_eq!(paths[0].contours.len(), single.contours.len());
        let ys = paths[0].contours.iter().flatten().flatten().map(|p| p[1]);
        assert!(ys.fold(f32::MAX, f32::min) >= 0.0, "inside the box, y down");
    }

    #[test]
    fn glyphs_morph_contour_by_contour() {
        let t = Text::default();
        let o = t.glyph_path(Font::DEFAULT, 'O', 40.0).unwrap();
        let c = t.glyph_path(Font::DEFAULT, 'C', 40.0).unwrap();
        assert_eq!((o.contours.len(), c.contours.len()), (2, 1));
        let m = crate::anim::Morph::new(&o, &c);
        for k in 0..=4 {
            let p = m.at(k as f32 / 4.0);
            assert_eq!(p.contours.len(), 2);
            for c in &p.contours {
                for (a, b) in c.iter().zip(c.iter().cycle().skip(1)) {
                    assert!((a[2][0] - b[0][0]).abs() < 1e-3 && (a[2][1] - b[0][1]).abs() < 1e-3);
                }
            }
        }
        // O's outline becomes C's; its hole (listed first) has no partner and
        // shrinks to a point.
        assert_eq!(m.at(0.0).contours[0], o.contours[0]);
        let hole = &m.at(1.0).contours[0];
        assert!(hole.iter().flatten().all(|p| p == &hole[0][0]));
    }

    #[test]
    fn a_line_height_spaces_lines_and_centers_the_text() {
        let t = Text::default();
        let own = t.layout("a\nb", Font::DEFAULT, 16.0, None);
        t.use_type((
            Fonts::default(),
            TextSizes {
                body: (16.0, 30.0).into(),
                ..TextSizes::default()
            },
            false,
        ));
        let set = t.layout("a\nb", Font::DEFAULT, TextSize::Body, None);
        assert_eq!((set.width, set.height), (own.width, 60.0));
        assert!((set.glyphs[1].y - set.glyphs[0].y - 30.0).abs() < 1e-3);
        let lead = (30.0 - t.line_height(Font::DEFAULT, 16.0)) / 2.0;
        assert!((set.glyphs[0].y - own.glyphs[0].y - lead).abs() < 1e-3);
        let cut = t.truncate("a b c", Font::DEFAULT, TextSize::Body, 12.0, 2);
        assert!(
            t.layout(&cut, Font::DEFAULT, TextSize::Body, Some(12.0))
                .height
                <= 60.0
        );
    }

    /// The words of `s` left to right as they are seen.
    fn seen<'a>(t: &Text, s: &'a str) -> Vec<&'a str> {
        let mut w = t.wrap(s, Font::DEFAULT, 20.0, None).words;
        w.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
        w.into_iter().map(|w| &s[w.range]).collect()
    }

    #[test]
    fn words_of_mixed_directions_are_seen_in_bidi_order() {
        let t = Text::default();
        assert_eq!(seen(&t, "אב גד הו"), ["הו", "גד", "אב"]);
        assert_eq!(seen(&t, "one אב גד two"), ["one", "גד", "אב", "two"]);
        assert_eq!(seen(&t, "אב one two גד"), ["גד", "one", "two", "אב"]);
        assert_eq!(seen(&t, "אב 12 גד"), ["גד", "12", "אב"]);
        // The interface's direction only decides for text without letters.
        t.rtl.set(true);
        assert_eq!(seen(&t, "one two"), ["one", "two"]);
        assert_eq!(seen(&t, "– !"), ["!", "–"]);
        assert_eq!(seen(&t, "+43 12"), ["+43", "12"], "numbers never turn");
        let isolated = "\u{2068}אב\u{2069} (\u{2068}3\u{2069})";
        assert!(seen(&t, isolated)[0].contains('3'), "the count follows");
    }

    #[test]
    fn punctuation_and_brackets_turn_with_their_word() {
        let t = Text::default();
        let l = t.layout("(אב)!", Font::DEFAULT, 20.0, None);
        let first = l.glyphs.iter().min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        let bang = t.layout("!", Font::DEFAULT, 20.0, None);
        assert_eq!(first.id, bang.glyphs[0].id, "it ends at the left");
        let open = t.layout("(", Font::DEFAULT, 20.0, None);
        assert_eq!(l.glyphs[1].id, open.glyphs[0].id, "still opens leftmost");
    }

    #[test]
    fn lines_start_at_the_right_in_a_right_to_left_interface() {
        let t = Text::default();
        t.rtl.set(true);
        let s = "אבגד הוזח טי";
        let one = t.layout(s, Font::DEFAULT, 20.0, None).width;
        let w = t.wrap(s, Font::DEFAULT, 20.0, Some(one - 1.0));
        assert_eq!(w.lines.len(), 2);
        assert_eq!(&s[w.lines[1].range.clone()], "טי");
        let right = |i: usize| w.words[i].rect.x + w.words[i].rect.w;
        assert!((right(0) - right(2)).abs() < 0.01, "both end at the edge");
        assert!(w.words[1].rect.x < w.words[0].rect.x);
    }
}
