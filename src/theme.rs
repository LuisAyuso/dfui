use crate::render::Color;

/// The colors widgets draw with. Return one from `App::theme`, or `provide`
/// one to restyle a subtree; the default is a light look.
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
            selected: Color::hex(0xe8eefc),
            track: Color::hex(0xd5d8e0),
            outline: Color::hex(0x8a8f9f),
            divider: Color::hex(0xdfe1e8),
            inverse: Color::hex(0x323232),
            on_inverse: Color::WHITE,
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
        // The ink mix nearest the background that still reaches `min` on both grounds.
        let toward_ink = |min: f32| {
            (1..=20)
                .map(|i| background.mix(ink, i as f32 / 20.0))
                .find(|c| c.contrast(background) >= min && c.contrast(surface) >= min)
                .unwrap_or(ink)
        };
        Theme {
            background,
            surface,
            ink,
            muted: toward_ink(4.5),
            accent,
            on_accent: accent.readable(background, ink),
            selected: surface.mix(accent, 0.12),
            track: background.mix(ink, 0.18),
            outline: toward_ink(3.0),
            divider: background.mix(ink, 0.14),
            inverse: ink,
            on_inverse: background,
        }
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
    /// The color this theme gives `role`.
    pub fn color(&self, role: Role) -> Color {
        match role {
            Role::Background => self.background,
            Role::Surface => self.surface,
            Role::Ink => self.ink,
            Role::Muted => self.muted,
            Role::Accent => self.accent,
            Role::OnAccent => self.on_accent,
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
