use taffy::{Display, FlexDirection, Style};

use super::Styled;
use crate::widget::{Element, Placement, State, Widget};

/// A child kept in the tree while hidden; see [`offstage`].
pub struct Offstage {
    child: [Element; 1],
    style: Style,
    hidden: bool,
}

/// `child`, or while `hidden` nothing: it takes no space, isn't painted and
/// gets no input, but keeps its state, tasks and scroll offsets. Tabs that
/// keep their pages, or a page over a list that keeps its place, are a
/// column of these with one shown.
pub fn offstage(hidden: bool, child: impl Into<Element>) -> Offstage {
    Offstage {
        child: [child.into()],
        style: Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
        hidden,
    }
}

impl From<Offstage> for Element {
    fn from(w: Offstage) -> Self {
        Element::new(w)
    }
}

impl Styled for Offstage {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Offstage {
    fn style(&self) -> Style {
        let mut s = self.style.clone();
        if self.hidden {
            s.display = Display::None;
        }
        s
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn inert(&self) -> bool {
        self.hidden
    }
    // Hidden, its children are clipped to its empty box.
    fn scrolls(&self) -> bool {
        self.hidden
    }
    fn scroll(&self, _: &mut State, _: Placement, _: web_time::Instant) -> Option<(f32, f32)> {
        self.hidden.then_some((0.0, 0.0))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use crate::widget::{Event, PaintCx};
    use crate::widgets::{button, column, scroll, stateful, text};
    use crate::{App, Bench};

    thread_local!(static PROBE: Cell<Option<f32>> = const { Cell::new(None) });

    struct Probe;
    impl Widget for Probe {
        fn style(&self) -> Style {
            Style {
                size: taffy::Size::from_lengths(100.0, 40.0),
                ..Style::default()
            }
        }
        fn paint(&self, cx: &mut PaintCx) {
            if PROBE.get().is_none() {
                PROBE.set(Some(cx.rect.y));
            }
        }
    }

    struct Tabs {
        second: bool,
        taps: Rc<Cell<i32>>,
    }
    impl App for Tabs {
        fn view(&self) -> Element {
            let taps = self.taps.clone();
            let counter = stateful(move |n: &i32, h| {
                taps.set(*n);
                button(text("+")).on_click(h.with(|n| *n += 1)).height(40.0)
            });
            let rows = (0..20).map(|_| Element::new(Probe));
            let first = column([counter.into(), scroll(column(rows)).height(100.0).into()]);
            column([
                offstage(self.second, first).into(),
                offstage(!self.second, text("second")).into(),
            ])
            .into()
        }
    }

    #[test]
    fn a_hidden_child_keeps_its_state_and_scroll_but_shows_nothing() {
        let taps = Rc::new(Cell::new(0));
        let app = Tabs {
            second: false,
            taps: taps.clone(),
        };
        let mut b = Bench::new(app, (200.0, 200.0));
        let tap = |b: &mut Bench<Tabs>| {
            b.event(Event::PointerDown { x: 10.0, y: 10.0 });
            b.event(Event::PointerUp { x: 10.0, y: 10.0 });
            b.settle();
        };
        let probe = |b: &mut Bench<Tabs>| {
            PROBE.set(None);
            b.paint();
            PROBE.take()
        };
        tap(&mut b);
        b.event(Event::Wheel {
            x: 10.0,
            y: 60.0,
            dx: 0.0,
            dy: 30.0,
        });
        b.settle();
        let scrolled = probe(&mut b);
        assert!(scrolled.is_some_and(|y| y < 40.0), "scrolled: {scrolled:?}");

        b.update(|a| a.second = true);
        b.settle();
        assert_eq!(probe(&mut b), None, "a hidden child isn't painted");
        tap(&mut b);
        assert_eq!(taps.get(), 1, "nor tapped");

        b.update(|a| a.second = false);
        b.settle();
        assert_eq!(taps.get(), 1, "its state is kept");
        assert_eq!(probe(&mut b), scrolled, "and its scroll offset");
    }

    thread_local!(static LOG: std::cell::RefCell<Vec<String>> = Default::default());

    struct Form {
        hidden: bool,
    }
    impl App for Form {
        fn view(&self) -> Element {
            let input = stateful(|v: &String, h| {
                LOG.with(|l| l.borrow_mut().push(format!("value {v}")));
                crate::widgets::text_input(v.clone()).on_change(h.set(|v: &mut String, s| *v = s))
            });
            let back = |name: &'static str| {
                crate::widgets::on_back(move |_| LOG.with(|l| l.borrow_mut().push(name.into())))
            };
            column([
                offstage(
                    self.hidden,
                    column([input.into(), back("back a").into()]),
                )
                .into(),
                offstage(!self.hidden, back("back b")).into(),
            ])
            .into()
        }
    }

    #[test]
    fn a_hidden_child_gets_no_keys_and_no_back() {
        let logged = || LOG.with(|l| l.take());
        let mut b = Bench::new(Form { hidden: false }, (200.0, 200.0));
        b.event(Event::PointerDown { x: 10.0, y: 10.0 });
        b.event(Event::PointerUp { x: 10.0, y: 10.0 });
        b.event(Event::Text("a".into()));
        b.advance(std::time::Duration::from_millis(100));
        assert_eq!(logged().last().map(String::as_str), Some("value a"));

        b.update(|f| f.hidden = true);
        b.advance(std::time::Duration::from_millis(100));
        logged();
        b.event(Event::Text("b".into()));
        b.event(Event::Back);
        b.advance(std::time::Duration::from_millis(100));
        assert_eq!(logged(), ["back b"], "typing and Back skip the hidden page");

        b.update(|f| f.hidden = false);
        b.advance(std::time::Duration::from_millis(100));
        assert!(logged().contains(&"value a".to_string()), "its text is kept");
        b.event(Event::Text("c".into()));
        b.advance(std::time::Duration::from_millis(100));
        assert_eq!(logged(), Vec::<String>::new(), "focus left it when hidden");
    }
}
