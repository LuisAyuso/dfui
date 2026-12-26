use std::any::Any;
use std::hash::{Hash, Hasher};

use crate::render::{Color, Radius, Shadow};
use crate::text::Fonts;
use crate::tokens;

/// `Theme::danger` on light grounds.
const RED: Color = Color::hex(0xd32f2f);

/// The colors, type and corners widgets draw with. Return one from
/// `App::theme`, or `provide` one to restyle a subtree; `Theme::default()` is
/// dfui's own light look, so set only what differs. `provide` also takes
/// [`Fonts`], [`TextSizes`], [`Radii`] or [`Shadows`] alone, which keeps the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// The window.
    pub background: Color,
    /// Dialogs, sheets, menus, input fields and thumbs.
    pub surface: Color,
    /// Text on `background` and `surface`.
    pub ink: Color,
    /// Secondary text.
    pub muted: Color,
    /// Buttons, active controls and focus.
    pub accent: Color,
    /// Text on `accent`.
    pub on_accent: Color,
    /// Error messages, and the fill of buttons that delete or can't be undone.
    pub danger: Color,
    /// Text and icons on `danger`.
    pub on_danger: Color,
    /// The chosen row of a menu.
    pub selected: Color,
    /// Behind sliders, progress bars and segments.
    pub track: Color,
    /// Input borders, unchecked toggles and radios, slider thumbs.
    pub outline: Color,
    /// The line under table headers and tab bars.
    pub divider: Color,
    /// Snackbars and tooltips, which contrast with the window.
    pub inverse: Color,
    /// Text on `inverse`.
    pub on_inverse: Color,
    /// What [`Font::DEFAULT`](crate::Font::DEFAULT), `BOLD` and the italics are.
    pub fonts: Fonts,
    /// What each [`TextSize`] is.
    pub text: TextSizes,
    /// What each [`Rounding`] step is.
    pub radius: Radii,
    /// What each [`Elevation`] step casts.
    pub shadow: Shadows,
    /// How long animations take, as a share of their normal time: 0.5 is
    /// twice as fast and 0 jumps to the end, for people who asked for less
    /// motion. Counts for every [`Animated`](crate::anim::Animated) value,
    /// but not for waits such as `spinner`. The app theme's applies
    /// everywhere; a provided theme's is ignored.
    pub motion: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            background: Color::WHITE,
            surface: Color::WHITE,
            ink: Color::hex(0x1d2030),
            muted: Color::hex(0x6b7080),
            accent: Color::hex(0x3b6fe0),
            on_accent: Color::WHITE,
            danger: RED,
            on_danger: Color::WHITE,
            selected: Color::hex(0xe8eefc),
            track: Color::hex(0xd5d8e0),
            outline: Color::hex(0x8a8f9f),
            divider: Color::hex(0xdfe1e8),
            inverse: Color::hex(0x323232),
            on_inverse: Color::WHITE,
            fonts: Fonts::default(),
            text: TextSizes::default(),
            radius: Radii::default(),
            shadow: Shadows::default(),
            motion: 1.0,
        }
    }
}

impl Theme {
    /// A dark counterpart to the default light theme.
    pub fn dark() -> Theme {
        Theme::from_colors(
            Color::hex(0x15171c),
            Color::hex(0x1f2229),
            Color::hex(0xe6e8ee),
            Color::hex(0x5b86ff),
        )
    }

    /// A theme from its four main colors, light or dark, with the rest worked
    /// out from them so text and control edges stay readable on both grounds.
    pub fn from_colors(background: Color, surface: Color, ink: Color, accent: Color) -> Theme {
        // The ink mix nearest `from` that still reaches `min` on both grounds.
        let toward_ink = |from: Color, min: f32| {
            (0..=20)
                .map(|i| from.mix(ink, i as f32 / 20.0))
                .find(|c| c.contrast(background) >= min && c.contrast(surface) >= min)
                .unwrap_or(ink)
        };
        let danger = toward_ink(RED, 4.5);
        Theme {
            background,
            surface,
            ink,
            muted: toward_ink(background, 4.5),
            accent,
            on_accent: accent.readable(background, ink),
            danger,
            on_danger: danger.readable(background, ink),
            selected: surface.mix(accent, 0.12),
            track: background.mix(ink, 0.18),
            outline: toward_ink(background, 3.0),
            divider: background.mix(ink, 0.14),
            inverse: ink,
            on_inverse: background,
            fonts: Fonts::default(),
            text: TextSizes::default(),
            radius: Radii::default(),
            shadow: Shadows::default(),
            motion: 1.0,
        }
    }
}

/// A text size with its line height. A number is a size whose lines are as
/// tall as the font asks, `16.0.into()`; a pair sets both, `(16.0, 24.0).into()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size, logical px.
    pub size: f32,
    /// From one baseline to the next, logical px, the text centered in it;
    /// the font's own if `None`.
    pub line: Option<f32>,
}

impl From<f32> for TextStyle {
    fn from(size: f32) -> Self {
        TextStyle { size, line: None }
    }
}

impl From<(f32, f32)> for TextStyle {
    fn from((size, line): (f32, f32)) -> Self {
        let line = Some(line);
        TextStyle { size, line }
    }
}

impl Hash for TextStyle {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (self.size.to_bits(), self.line.map(f32::to_bits)).hash(h);
    }
}

/// The text sizes of a theme; [`tokens::text`] by default.
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct TextSizes {
    /// Badges and tooltips.
    pub small: TextStyle,
    /// Chips, tables, tabs, snackbars and secondary text.
    pub label: TextStyle,
    /// Body text and the labels of buttons and fields.
    pub body: TextStyle,
    /// Dialog titles.
    pub title: TextStyle,
    /// Page titles.
    pub headline: TextStyle,
}

impl Default for TextSizes {
    fn default() -> Self {
        TextSizes {
            small: tokens::text::SMALL.into(),
            label: tokens::text::LABEL.into(),
            body: tokens::text::BODY.into(),
            title: tokens::text::TITLE.into(),
            headline: tokens::text::HEADLINE.into(),
        }
    }
}

impl TextSizes {
    /// The font size and line height of `size`.
    pub fn style(&self, size: TextSize) -> TextStyle {
        match size {
            TextSize::Fixed(px) => px.into(),
            TextSize::Small => self.small,
            TextSize::Label => self.label,
            TextSize::Body => self.body,
            TextSize::Title => self.title,
            TextSize::Headline => self.headline,
        }
    }
}

/// How large text is: a fixed size or one of the theme's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextSize {
    /// Logical px, whatever the theme; a plain number converts to it.
    Fixed(f32),
    /// [`TextSizes::small`].
    Small,
    /// [`TextSizes::label`].
    Label,
    /// [`TextSizes::body`].
    Body,
    /// [`TextSizes::title`].
    Title,
    /// [`TextSizes::headline`].
    Headline,
}

impl From<f32> for TextSize {
    fn from(px: f32) -> Self {
        TextSize::Fixed(px)
    }
}

impl Hash for TextSize {
    fn hash<H: Hasher>(&self, h: &mut H) {
        std::mem::discriminant(self).hash(h);
        if let TextSize::Fixed(px) = self {
            px.to_bits().hash(h);
        }
    }
}

/// The corner radii of a theme; [`tokens::radius`] by default. Each takes one
/// number for all corners, `6.0.into()`, or four.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// Small parts: checkboxes, tooltips, menu rows.
    pub small: Radius,
    /// Controls and floating surfaces: buttons, fields, menus, snackbars.
    pub medium: Radius,
    /// Large surfaces: dialogs and sheets.
    pub large: Radius,
}

impl Default for Radii {
    fn default() -> Self {
        Radii {
            small: Radius::all(tokens::radius::SMALL),
            medium: Radius::all(tokens::radius::MEDIUM),
            large: Radius::all(tokens::radius::LARGE),
        }
    }
}

/// How round a box's corners are: a fixed [`Radius`] or one of the theme's.
/// A number, or four in the order of [`Radius`], converts to a fixed one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rounding {
    /// This radius, whatever the theme.
    Fixed(Radius),
    /// [`Radii::small`].
    Small,
    /// [`Radii::medium`].
    Medium,
    /// [`Radii::large`].
    Large,
}

impl From<f32> for Rounding {
    fn from(r: f32) -> Self {
        Rounding::Fixed(r.into())
    }
}

impl From<[f32; 4]> for Rounding {
    fn from(r: [f32; 4]) -> Self {
        Rounding::Fixed(r.into())
    }
}

impl From<Radius> for Rounding {
    fn from(r: Radius) -> Self {
        Rounding::Fixed(r)
    }
}

/// The shadows of a theme. `Shadow::default()`, which is transparent, casts
/// none; a dark theme may want them stronger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    /// Parts resting on the page: buttons, thumbs, cards.
    pub low: Shadow,
    /// What floats over the page: dialogs, sheets, menus.
    pub high: Shadow,
}

impl Default for Shadows {
    fn default() -> Self {
        Shadows {
            low: Shadow {
                color: Color::BLACK.alpha(0.2),
                offset: (0.0, 1.0),
                blur: 3.0,
            },
            high: Shadow {
                color: Color::BLACK.alpha(0.25),
                offset: (0.0, 4.0),
                blur: 16.0,
            },
        }
    }
}

/// How far a box seems to float: one of the theme's shadows or a fixed one.
/// It only sets the shadow, not what is drawn on top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Elevation {
    /// This shadow, whatever the theme.
    Fixed(Shadow),
    /// [`Shadows::low`].
    Low,
    /// [`Shadows::high`].
    High,
}

impl From<Shadow> for Elevation {
    fn from(s: Shadow) -> Self {
        Elevation::Fixed(s)
    }
}

/// A [`Theme`] color by name, resolved where the widget is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// [`Theme::background`].
    Background,
    /// [`Theme::surface`].
    Surface,
    /// [`Theme::ink`].
    Ink,
    /// [`Theme::muted`].
    Muted,
    /// [`Theme::accent`].
    Accent,
    /// [`Theme::on_accent`].
    OnAccent,
    /// [`Theme::danger`].
    Danger,
    /// [`Theme::on_danger`].
    OnDanger,
    /// [`Theme::selected`].
    Selected,
    /// [`Theme::track`].
    Track,
    /// [`Theme::outline`].
    Outline,
    /// [`Theme::divider`].
    Divider,
    /// [`Theme::inverse`].
    Inverse,
    /// [`Theme::on_inverse`].
    OnInverse,
}

impl Theme {
    /// This theme with what `v` replaces of it, if `v` is a theme or a part of one.
    pub(crate) fn with(&self, v: &dyn Any) -> Option<Theme> {
        let mut t = *self;
        if let Some(&v) = v.downcast_ref::<Theme>() {
            t = v;
        } else if let Some(&v) = v.downcast_ref::<Fonts>() {
            t.fonts = v;
        } else if let Some(&v) = v.downcast_ref::<TextSizes>() {
            t.text = v;
        } else if let Some(&v) = v.downcast_ref::<Radii>() {
            t.radius = v;
        } else {
            t.shadow = *v.downcast_ref::<Shadows>()?;
        }
        Some(t)
    }

    /// The corners this theme gives `r`.
    pub fn round(&self, r: impl Into<Rounding>) -> Radius {
        match r.into() {
            Rounding::Fixed(r) => r,
            Rounding::Small => self.radius.small,
            Rounding::Medium => self.radius.medium,
            Rounding::Large => self.radius.large,
        }
    }

    /// The shadow this theme gives `e`.
    pub fn elevate(&self, e: impl Into<Elevation>) -> Shadow {
        match e.into() {
            Elevation::Fixed(s) => s,
            Elevation::Low => self.shadow.low,
            Elevation::High => self.shadow.high,
        }
    }

    /// The color this theme gives `role`.
    pub fn color(&self, role: Role) -> Color {
        match role {
            Role::Background => self.background,
            Role::Surface => self.surface,
            Role::Ink => self.ink,
            Role::Muted => self.muted,
            Role::Accent => self.accent,
            Role::OnAccent => self.on_accent,
            Role::Danger => self.danger,
            Role::OnDanger => self.on_danger,
            Role::Selected => self.selected,
            Role::Track => self.track,
            Role::Outline => self.outline,
            Role::Divider => self.divider,
            Role::Inverse => self.inverse,
            Role::OnInverse => self.on_inverse,
        }
    }
}

/// What a widget paints with: a fixed color, a theme role, or whatever
/// contrasts with the button or surface around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ink {
    /// This color, whatever the theme.
    Fixed(Color),
    /// The theme's color for this role.
    Role(Role),
    #[default]
    /// The content color of the nearest `button` or `container` with `content`;
    /// [`Role::Ink`] outside them.
    Content,
}

impl From<Color> for Ink {
    fn from(c: Color) -> Self {
        Ink::Fixed(c)
    }
}

impl From<Role> for Ink {
    fn from(r: Role) -> Self {
        Ink::Role(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_text_roles_reach_wcag_aa() {
        let t = Theme::default();
        for (name, fg, bg) in [
            ("ink/background", t.ink, t.background),
            ("ink/surface", t.ink, t.surface),
            ("muted/surface", t.muted, t.surface),
            ("on_accent/accent", t.on_accent, t.accent),
            ("danger/background", t.danger, t.background),
            ("danger/surface", t.danger, t.surface),
            ("on_danger/danger", t.on_danger, t.danger),
            ("on_inverse/inverse", t.on_inverse, t.inverse),
        ] {
            assert!(fg.contrast(bg) >= 4.5, "{name}: {}", fg.contrast(bg));
        }
    }

    /// WCAG 1.4.11: edges that show a control and its state need 3:1.
    #[test]
    fn default_control_edges_reach_wcag_non_text() {
        let t = Theme::default();
        for (name, fg, bg) in [
            ("outline/background", t.outline, t.background),
            ("outline/surface", t.outline, t.surface),
            // Also the focus ring, around controls on either.
            ("accent/background", t.accent, t.background),
            ("accent/surface", t.accent, t.surface),
            ("accent/track", t.accent, t.track),
        ] {
            assert!(fg.contrast(bg) >= 3.0, "{name}: {}", fg.contrast(bg));
        }
    }

    #[test]
    fn the_dark_theme_stays_readable() {
        let t = Theme::dark();
        for (name, fg, bg, min) in [
            ("muted/surface", t.muted, t.surface, 4.5),
            ("ink/selected", t.ink, t.selected, 4.5),
            ("on_accent/accent", t.on_accent, t.accent, 4.5),
            ("danger/background", t.danger, t.background, 4.5),
            ("danger/surface", t.danger, t.surface, 4.5),
            ("on_danger/danger", t.on_danger, t.danger, 4.5),
            ("on_inverse/inverse", t.on_inverse, t.inverse, 4.5),
            ("outline/background", t.outline, t.background, 3.0),
            ("outline/surface", t.outline, t.surface, 3.0),
        ] {
            assert!(fg.contrast(bg) >= min, "{name}: {}", fg.contrast(bg));
        }
        // Fills stay close to the dark ground, unlike the light defaults.
        for (name, c) in [
            ("selected", t.selected),
            ("track", t.track),
            ("divider", t.divider),
        ] {
            assert!(c.contrast(t.background) < 2.0, "{name} too bright: {c:?}");
        }
    }
}

#[cfg(test)]
mod font_tests {
    use std::cell::RefCell;

    use super::*;
    use crate::text::Font;
    use crate::widget::{Element, PaintCx, Widget};
    use crate::widgets::{Styled, button, column, overlays, provide, text};
    use crate::{App, Bench, Event};
    use std::time::Duration;

    thread_local!(static WIDTHS: RefCell<Vec<(f32, f32)>> = Default::default());

    /// Logs its measured width and that of its text as it paints.
    struct Probe;
    impl Widget for Probe {
        fn measure(
            &self,
            _: taffy::Size<Option<f32>>,
            _: taffy::Size<taffy::AvailableSpace>,
            text: &crate::Text,
        ) -> taffy::Size<f32> {
            let l = text.layout("Widths", Font::DEFAULT, 50.0, None);
            taffy::Size {
                width: l.width,
                height: l.height,
            }
        }
        fn style(&self) -> taffy::Style {
            taffy::Style {
                align_self: Some(taffy::AlignItems::FLEX_START),
                ..Default::default()
            }
        }
        fn paint(&self, cx: &mut PaintCx) {
            let w = cx.measure("Widths", Font::DEFAULT, 50.0, None).width;
            WIDTHS.with(|l| l.borrow_mut().push((cx.rect.w, w)));
        }
    }

    const BOLD: Fonts = Fonts::new(Font::BOLD, Font::BOLD);

    #[derive(Default)]
    struct Page {
        app: Fonts,
        inner: Fonts,
    }
    impl App for Page {
        fn view(&self) -> Element {
            let themed = Theme {
                fonts: self.inner,
                ..Theme::default()
            };
            column([
                Element::new(Probe),
                provide(self.inner, Element::new(Probe)).into(),
                provide(themed, Element::new(Probe)).into(),
                Element::new(Probe),
            ])
            .into()
        }
        fn theme(&self) -> Theme {
            Theme {
                fonts: self.app,
                ..Theme::default()
            }
        }
    }

    #[test]
    fn a_subtree_measures_and_paints_in_its_own_fonts() {
        let widths = |b: &mut Bench<Page>| {
            WIDTHS.take();
            b.paint();
            let w = WIDTHS.take();
            assert!(w.iter().all(|(m, p)| m == p), "laid out as painted: {w:?}");
            w.into_iter().map(|p| p.0).collect::<Vec<_>>()
        };
        let mut b = Bench::new(Page::default(), (600.0, 400.0));
        let plain = widths(&mut b)[0];
        b.update(|a| a.inner = BOLD);
        let bold = widths(&mut b)[1];
        assert!(bold > plain);
        assert_eq!(widths(&mut b), [plain, bold, bold, plain]);
        b.update(|a| (a.app, a.inner) = (BOLD, Fonts::default()));
        assert_eq!(widths(&mut b), [bold, plain, plain, bold]);
    }

    thread_local!(static SIZES: RefCell<Vec<(f32, f32, f32)>> = Default::default());

    /// Logs its measured and painted title size, and the theme's small radius.
    struct Title;
    impl Widget for Title {
        fn measure(
            &self,
            _: taffy::Size<Option<f32>>,
            _: taffy::Size<taffy::AvailableSpace>,
            text: &crate::Text,
        ) -> taffy::Size<f32> {
            taffy::Size::length(text.px(TextSize::Title))
        }
        fn style(&self) -> taffy::Style {
            taffy::Style::default()
        }
        fn paint(&self, cx: &mut PaintCx) {
            let small = cx.theme.round(Rounding::Small).top_left;
            let px = cx.px(TextSize::Title);
            SIZES.with(|l| l.borrow_mut().push((cx.rect.h, px, small)));
        }
    }

    #[derive(Default)]
    struct Flat(bool);
    impl App for Flat {
        fn view(&self) -> Element {
            let raised = column([]).shadow(Elevation::Low);
            let none = Shadows {
                low: Shadow::default(),
                ..Shadows::default()
            };
            if self.0 {
                provide(none, raised).into()
            } else {
                provide(Shadows::default(), raised).into()
            }
        }
    }

    #[test]
    fn a_theme_can_drop_the_shadows() {
        let mut b = Bench::new(Flat(false), (100.0, 100.0));
        let raised = b.paint();
        b.update(|a| a.0 = true);
        assert_eq!(b.paint() + 1, raised);
    }

    struct Sized(f32);
    impl App for Sized {
        fn view(&self) -> Element {
            let text = TextSizes {
                title: self.0.into(),
                ..TextSizes::default()
            };
            let radius = Radii {
                small: 6.0.into(),
                ..Radii::default()
            };
            let inner = column([
                Element::new(Title),
                provide(radius, Element::new(Title)).into(),
            ]);
            column([Element::new(Title), provide(text, inner).into()]).into()
        }
    }

    #[test]
    fn a_subtree_sets_text_sizes_and_radii_apart() {
        let mut b = Bench::new(Sized(40.0), (600.0, 400.0));
        SIZES.take();
        b.paint();
        assert_eq!(
            SIZES.take(),
            [(20.0, 20.0, 4.0), (40.0, 40.0, 4.0), (40.0, 40.0, 6.0)]
        );
        b.update(|a| a.0 = 30.0);
        SIZES.take();
        b.paint();
        assert_eq!(SIZES.take()[2], (30.0, 30.0, 6.0));
    }

    struct Paced(f32);
    impl App for Paced {
        fn view(&self) -> Element {
            overlays(|ov| {
                button(text("Open"))
                    .on_click(move |cx| ov.confirm(cx, "Sure?", "", "Yes", "No", |_| {}))
            })
            .fill()
            .into()
        }
        fn theme(&self) -> Theme {
            Theme {
                motion: self.0,
                ..Theme::default()
            }
        }
    }

    #[test]
    fn motion_scales_how_long_a_dialog_takes_to_leave() {
        let gone = |motion: f32, wait: u64| {
            let mut b = Bench::new(Paced(motion), (400.0, 300.0));
            let closed = b.paint();
            b.event(Event::PointerDown { x: 20.0, y: 20.0 });
            b.event(Event::PointerUp { x: 20.0, y: 20.0 });
            b.advance(Duration::from_secs(2));
            assert!(b.paint() > closed, "open");
            b.event(Event::Back);
            b.advance(Duration::from_millis(wait));
            b.paint() == closed
        };
        assert!(gone(0.0, 1), "no motion: at once");
        assert!(!gone(1.0, 200) && gone(1.0, 400));
        assert!(!gone(2.0, 400) && gone(2.0, 700));
    }
}
