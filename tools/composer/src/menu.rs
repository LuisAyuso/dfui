//! A desktop menu bar: titles in a row, each with a popup of commands.

use std::rc::Rc;

use dfui::taffy::{AlignItems, FlexDirection, Style};
use dfui::widgets::{Styled, button, column, container, popup, row, spacer, stateful, text};
use dfui::{Element, Elevation, Event, EventCx, Role, Rounding, Widget};

type Run = Rc<dyn Fn(&mut EventCx)>;

/// A line of a menu.
pub enum Entry {
    Command(Command),
    Line,
}

pub struct Command {
    label: &'static str,
    keys: &'static str,
    enabled: bool,
    checked: bool,
    run: Run,
}

/// A command with the keys that also run it, shown at its end.
pub fn command(
    label: &'static str,
    keys: &'static str,
    run: impl Fn(&mut EventCx) + 'static,
) -> Command {
    Command {
        label,
        keys,
        enabled: true,
        checked: false,
        run: Rc::new(run),
    }
}

impl Command {
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }
}

impl From<Command> for Entry {
    fn from(c: Command) -> Entry {
        Entry::Command(c)
    }
}

/// A click opens a menu; with one open, the pointer moves on to the others.
pub fn bar(menus: Vec<(&'static str, Vec<Entry>)>) -> Element {
    stateful(move |&open: &Option<usize>, h| {
        row(menus.iter().enumerate().map(|(i, (title, entries))| {
            let shown = open == Some(i);
            let head = button(text(*title).color(Role::Ink))
                .flat()
                .color(if shown { Role::Selected } else { Role::Surface })
                .radius(Rounding::Small)
                .padding_xy(9.0, 3.0)
                .min_height(crate::CONTROL)
                .on_click(h.with(move |o| *o = Some(i)));
            let head = Enter {
                child: [head.into()],
                run: Box::new(move |cx| {
                    if open.is_some() && !shown {
                        cx.update(h, move |o| *o = Some(i));
                    }
                }),
            };
            let list = shown.then(|| {
                let rows = entries.iter().map(|e| match e {
                    Entry::Line => container(spacer().height(1.0).bg(Role::Divider))
                        .padding_xy(8.0, 4.0)
                        .into(),
                    Entry::Command(c) => {
                        let run = c.run.clone();
                        item(c)
                            .on_click(move |cx| {
                                cx.update(h, |o| *o = None);
                                run(cx);
                            })
                            .into()
                    }
                });
                let list = column(rows)
                    .min_width(210.0)
                    .bg(Role::Surface)
                    .radius(Rounding::Medium)
                    .padding(4.0)
                    .shadow(Elevation::High);
                popup(list).on_dismiss(h.with(|o| *o = None))
            });
            column([Element::new(head), list.into()]).into()
        }))
        .gap(2.0)
    })
    .into()
}

fn item(c: &Command) -> dfui::widgets::Button {
    let mark = if c.checked { "✓" } else { "" };
    button(
        row([
            text(mark).color(Role::Ink).width(16.0).shrink(0.0).into(),
            text(c.label).color(Role::Ink).grow(1.0).into(),
            text(c.keys).color(Role::Muted).into(),
        ])
        .gap(6.0)
        .align(AlignItems::CENTER),
    )
    .list_item()
    .radius(Rounding::Small)
    .padding_xy(8.0, 3.0)
    .min_height(crate::CONTROL)
    .enabled(c.enabled)
}

/// Runs `run` as a pointer moves over its child.
struct Enter {
    child: [Element; 1],
    run: Box<dyn Fn(&mut EventCx)>,
}

impl Widget for Enter {
    fn style(&self) -> Style {
        Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        }
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        if let Event::PointerMove { x, y } = *ev
            && cx.hit(x, y)
        {
            (self.run)(cx);
        }
    }
}
