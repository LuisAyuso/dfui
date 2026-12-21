use crate::theme::Elevation;
use crate::theme::Rounding;
use crate::tokens;
use std::any::Any;
use std::time::Duration;

use taffy::{
    AlignItems, FlexDirection, JustifyContent, LengthPercentage, LengthPercentageAuto, Size, Style,
};

use super::Styled;
use super::label::Emphasis;
use crate::anim::{Animated, Lerp, ease};
use crate::render::Color;
use crate::theme::{Ink, Role};
use crate::widget::{Element, Event, EventCx, Focus, Key, PaintCx, Widget};

pub(crate) type Handler = Box<dyn Fn(&mut EventCx)>;

const FADE: Duration = tokens::motion::SHORT;
const FIRST_FRAME: Duration = Duration::from_millis(8);

use tokens::gesture::{DOUBLE_TAP, LONG_PRESS, SLOP};

/// Press and hover tracking for tappable widgets, public for custom ones:
/// keep one in the widget's state and pass it each event with
/// [`gesture`](Tap::gesture).
#[derive(Default)]
pub struct Tap {
    pub(crate) pressed: bool,
    pub(crate) hovered: bool,
    /// Where and when the current press started.
    down: Option<(web_time::Instant, f32, f32)>,
    long_fired: bool,
    /// The last tap, for spotting a double tap.
    last: Option<(web_time::Instant, f32, f32)>,
}

/// What a [`Tap`] recognized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Pressed and released inside, without moving away or holding long.
    Tap,
    /// A second tap soon after and near the first; the first was reported
    /// as a `Tap` already.
    DoubleTap,
    /// Held still for half a second; its release is no tap.
    LongPress,
}

impl Tap {
    /// Whether the pointer is down on the widget.
    pub fn pressed(&self) -> bool {
        self.pressed
    }

    /// Whether the pointer is over the widget.
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// Feeds `ev` and returns the gesture it completes. Asks for the
    /// [`Event::Timer`] a long press needs, and keeps the press and its
    /// release from widgets under this one, as buttons do.
    pub fn gesture(&mut self, ev: &Event, cx: &mut EventCx) -> Option<Gesture> {
        let now = cx.now;
        match *ev {
            Event::PointerDown { x, y } if cx.hit(x, y) => {
                (self.pressed, self.long_fired) = (true, false);
                self.down = Some((now, x, y));
                cx.wake_at(now + LONG_PRESS);
                cx.claim();
                None
            }
            Event::PointerMove { x, y } => {
                self.hovered = cx.hit(x, y);
                if self.down.is_some_and(|d| (x - d.1).hypot(y - d.2) > SLOP) {
                    (self.pressed, self.down) = (false, None);
                }
                None
            }
            Event::Timer => {
                let due = self.down.is_some_and(|d| now >= d.0 + LONG_PRESS);
                if self.pressed && !self.long_fired && due {
                    self.long_fired = true;
                    return Some(Gesture::LongPress);
                }
                None
            }
            Event::PointerUp { x, y } => {
                let tapped = std::mem::take(&mut self.pressed) && cx.hit(x, y) && !self.long_fired;
                self.down = None;
                if !tapped {
                    return None;
                }
                cx.claim();
                let double = self.last.take().is_some_and(|l| {
                    now <= l.0 + DOUBLE_TAP && (x - l.1).hypot(y - l.2) <= SLOP * 2.0
                });
                if double {
                    return Some(Gesture::DoubleTap);
                }
                self.last = Some((now, x, y));
                Some(Gesture::Tap)
            }
            Event::Cancel => {
                *self = Tap::default();
                None
            }
            Event::Leave => {
                self.hovered = false;
                None
            }
            _ => None,
        }
    }

    /// Returns whether `ev` completes a tap: pressed and released inside.
    pub(crate) fn event(&mut self, ev: &Event, cx: &EventCx) -> bool {
        let hit = match *ev {
            Event::PointerDown { x, y }
            | Event::PointerMove { x, y }
            | Event::PointerUp { x, y } => cx.hit(x, y),
            _ => false,
        };
        match ev {
            Event::PointerDown { .. } if hit => self.pressed = true,
            Event::PointerMove { .. } => self.hovered = hit,
            Event::PointerUp { .. } => return std::mem::take(&mut self.pressed) && hit,
            Event::Cancel => *self = Tap::default(),
            Event::Leave => self.hovered = false,
            _ => {}
        }
        false
    }
    /// Feeds `ev` to the [`Tap`] that `field` finds in the widget's state `S`.
    /// Returns whether a tap completed and whether its look changed.
    pub(crate) fn feed<S: Default + 'static>(
        ev: &Event,
        cx: &mut EventCx,
        field: fn(&mut S) -> &mut Tap,
    ) -> (bool, bool) {
        // Enter or Space on the focused widget is a tap.
        if cx.focused && matches!(ev, Event::Key(Key::Enter | Key::Char(' '))) {
            cx.stop();
            return (true, false);
        }
        let mut tap = std::mem::take(field(cx.state.get::<S>()));
        let before = (tap.pressed, tap.hovered);
        let pressed = tap.pressed;
        let fire = tap.event(ev, cx);
        // The press and its release are this widget's, not what lies under it.
        if tap.pressed && !pressed || fire {
            cx.claim();
        }
        let changed = (tap.pressed, tap.hovered) != before;
        *field(cx.state.get::<S>()) = tap;
        (fire, changed)
    }
}

#[derive(Default)]
struct ButtonState {
    tap: Tap,
    /// 0..=1 toward the hovered and pressed looks.
    hover: Animated<f32>,
    press: Animated<f32>,
}

/// A tappable box built by [`button`]; see there.
pub struct Button {
    child: [Element; 1],
    on_click: Option<Handler>,
    style: Style,
    color: Ink,
    radius: Rounding,
    flat: bool,
    enabled: bool,
    /// Labels inside turn bold with the press.
    emphasis: Emphasis,
}

/// Tappable box around `child`; `on_click` runs on a release inside it.
/// Text in it morphs to bold while pressed.
#[doc = example!("button")]
pub fn button(child: impl Into<Element>) -> Button {
    Button {
        child: [child.into()],
        on_click: None,
        style: Style {
            padding: taffy::Rect {
                left: LengthPercentage::length(16.0),
                right: LengthPercentage::length(16.0),
                top: LengthPercentage::length(10.0),
                bottom: LengthPercentage::length(10.0),
            },
            min_size: Size {
                width: LengthPercentageAuto::auto(),
                height: LengthPercentageAuto::length(super::CONTROL_HEIGHT),
            },
            align_items: AlignItems::CENTER,
            justify_content: JustifyContent::CENTER,
            ..Style::default()
        },
        color: Role::Accent.into(),
        radius: Rounding::Medium,
        flat: false,
        enabled: true,
        emphasis: Emphasis(
            Default::default(),
            Default::default(),
            Role::OnAccent.into(),
            true,
        ),
    }
}

impl Button {
    /// Runs on release inside the button, e.g. to `update` local state.
    pub fn on_click(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
    /// Background color; [`Role::Accent`] by default. Text and icons inside
    /// that keep their default color take one that reads on it.
    pub fn color(mut self, c: impl Into<Ink>) -> Self {
        self.color = c.into();
        self.emphasis.2 = on(self.color);
        self
    }
    /// Corners, as [`Container::radius`](super::Container::radius) takes
    /// them; [`Rounding::Medium`] by default.
    pub fn radius(mut self, r: impl Into<Rounding>) -> Self {
        self.radius = r.into();
        self
    }
    /// No drop shadow; it keeps the accent fill and centres its child. For
    /// the rows of a list, see [`Button::list_item`].
    pub fn flat(mut self) -> Self {
        self.flat = true;
        self
    }
    /// A row of a list: no shadow, the surface color so only hover and press
    /// show, ink-colored text, as wide as its parent with the child stretched
    /// across it, e.g. `button(row([name.grow(1.0), value])).list_item()`.
    /// `color` after it marks a selected row.
    pub fn list_item(mut self) -> Self {
        self.flat = true;
        self.color = Role::Surface.into();
        self.emphasis.2 = Role::Ink.into();
        self.emphasis.3 = false;
        self.style.flex_direction = FlexDirection::Column;
        self.style.align_items = AlignItems::STRETCH;
        self.style.justify_content = JustifyContent::CENTER;
        self.fill_width()
    }
    /// When false the button is dimmed and ignores input; it keeps its size.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

/// The content ink that reads on a button filled with `fill`.
fn on(fill: Ink) -> Ink {
    match fill {
        Ink::Role(Role::Accent) => Role::OnAccent.into(),
        Ink::Role(Role::Danger) => Role::OnDanger.into(),
        Ink::Role(Role::Inverse | Role::Ink | Role::Muted) => Role::OnInverse.into(),
        Ink::Role(_) | Ink::Content => Role::Ink.into(),
        Ink::Fixed(c) => {
            let lin = |v: f32| match v <= 0.04045 {
                true => v / 12.92,
                false => ((v + 0.055) / 1.055).powf(2.4),
            };
            let l = 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
            // Above this, black contrasts more than white (WCAG).
            match l > 0.179 {
                true => Color::BLACK.into(),
                false => Color::WHITE.into(),
            }
        }
    }
}

impl From<Button> for Element {
    fn from(w: Button) -> Self {
        Element::new(w)
    }
}

impl Styled for Button {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Button {
    fn focus(&self) -> Option<Focus> {
        let radius = self.radius;
        (self.enabled && self.on_click.is_some()).then_some(Focus {
            radius,
            keyboard: None,
        })
    }
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn provide(&self) -> Option<&dyn Any> {
        Some(&self.emphasis)
    }
    fn paint(&self, cx: &mut PaintCx) {
        let now = cx.now;
        let s = cx.state.get::<ButtonState>();
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let (hovered, pressed) = (s.tap.hovered && self.enabled, s.tap.pressed && self.enabled);
        // Started a frame back, so the frame that answers the pointer already changes.
        let start = now.checked_sub(FIRST_FRAME).unwrap_or(now);
        s.hover.to(flag(hovered), start, FADE, ease::out_cubic);
        s.press.to(flag(pressed), start, FADE, ease::out_cubic);
        let (hover, press) = (s.hover.get(now), s.press.get(now));
        self.emphasis.0.set(press);
        self.emphasis.1.set(!self.enabled);
        if s.hover.running(now) || s.press.running(now) {
            cx.request_frame();
        }
        // A state layer of the content color: it lightens dark fills and darkens light ones.
        let c = cx.color(self.color);
        let layer = Color {
            a: c.a,
            ..cx.color(self.emphasis.2)
        };
        let k = 0.0.lerp(0.1, hover).lerp(0.2, press);
        let fill = Color {
            a: if self.enabled { c.a } else { c.a * 0.4 },
            ..c.lerp(layer, k)
        };
        if press < 1.0 && !self.flat && self.enabled {
            let mut sh = cx.theme.elevate(Elevation::Low);
            sh.color.a *= 1.0 - press;
            cx.shadow(cx.rect, self.radius, sh);
        }
        cx.fill(cx.rect, self.radius, fill);
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if !self.enabled {
            cx.state.get::<ButtonState>().tap = Tap::default();
            return;
        }
        let (fire, changed) = Tap::feed(ev, cx, |s: &mut ButtonState| &mut s.tap);
        if changed {
            cx.request_redraw();
        }
        if fire && let Some(f) = &self.on_click {
            f(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::text;

    #[test]
    fn content_reads_on_the_fill() {
        let ink = |b: Button| b.emphasis.2;
        assert_eq!(ink(button(text("x"))), Role::OnAccent.into());
        let delete = button(text("x")).color(Role::Danger);
        assert_eq!(ink(delete), Role::OnDanger.into());
        assert_eq!(
            ink(button(text("x")).color(Role::Surface)),
            Role::Ink.into()
        );
        assert_eq!(
            ink(button(text("x")).color(Role::Inverse)),
            Role::OnInverse.into()
        );
        assert_eq!(
            ink(button(text("x")).color(Color::hex(0xe1e3ea))),
            Color::BLACK.into()
        );
        assert_eq!(
            ink(button(text("x")).color(Color::hex(0x3b6fe0))),
            Color::WHITE.into()
        );
        assert_eq!(
            ink(button(text("x")).color(Role::Selected).list_item()),
            Role::Ink.into()
        );
    }
}
