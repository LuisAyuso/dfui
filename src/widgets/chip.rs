use crate::theme::TextSize;
use crate::tokens;
use taffy::{AlignItems, LengthPercentageAuto, Position};

use super::{Button, Container, Styled, button, container, text};
use crate::theme::Role;
use crate::widget::Element;

const OVERHANG: f32 = 6.0;
/// On the 4 px grid and at WCAG's minimum target.
const HEIGHT: f32 = 24.0;

/// A small rounded label; restyle with `.bg` and `.content`.
#[doc = example!("chip")]
pub fn chip(label: impl Into<String>) -> Container {
    container(text(label).size(TextSize::Label))
        .bg(Role::Track)
        .content(Role::Ink)
        .radius(tokens::radius::PILL)
        .padding_xy(10.0, 4.0)
        .min_height(HEIGHT)
}

/// A chip to tap, filled while `selected`; handle it with `.on_click`.
pub fn choice_chip(label: impl Into<String>, selected: bool) -> Button {
    let (fill, ink) = match selected {
        true => (Role::Accent, Role::OnAccent),
        false => (Role::Track, Role::Ink),
    };
    button(text(label).size(TextSize::Label).color(ink))
        .color(fill)
        .radius(tokens::radius::PILL)
        .flat()
        .padding_xy(10.0, 4.0)
        .min_height(HEIGHT)
}

/// `label` over the top right corner of `child`, such as a count; it takes
/// no layout space. In a column it stretches like any child, so the corner
/// is the column's.
pub fn badge(child: impl Into<Element>, label: impl Into<String>) -> Container {
    let mut mark = container(text(label).size(TextSize::Small))
        .bg(Role::Inverse)
        .content(Role::OnInverse)
        .radius(tokens::radius::PILL)
        .padding_xy(5.0, 1.0)
        .min_width(16.0)
        .align(AlignItems::CENTER);
    let s = mark.style_mut();
    s.position = Position::Absolute;
    s.inset.top = LengthPercentageAuto::length(-OVERHANG);
    s.inset.right = LengthPercentageAuto::length(-OVERHANG);
    let mut host = container(child).child(mark);
    host.style_mut().position = Position::Relative;
    host
}
